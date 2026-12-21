//! The optional Android Java runtime shared by preparation and future Java Edition instances.
//!
//! Keep the verified OpenJDK archive in app-private storage instead of deleting it after
//! horizon-prepare. The APK's launcher executables remain in nativeLibraryDir: Android does not
//! let an app execute arbitrary binaries from its data directory.
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, PoisonError};

const RUNTIME_FOLDER: &str = "java-runtime/jre25";
static INSTALL_LOCK: Mutex<()> = Mutex::new(());

/// The app-private folder holding the verified Java 25 runtime.
pub(crate) fn home() -> PathBuf {
    horizon_client::logging::private_home().join(RUNTIME_FOLDER)
}

/// Download and unpack the runtime for this device's ABI, verifying the pinned SHA-256.
/// A single lock prevents preparation and Java-mode setup from unpacking into the same folder.
pub(crate) fn install(
    progress: &dyn Fn(u64, u64),
    cancelled: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    let runtime = starling_account::java::android_runtime(std::env::consts::ARCH)
        .ok_or_else(|| {
            format!(
                "Java 25 is not available for this Android architecture ({}).",
                std::env::consts::ARCH
            )
        })?;
    let _guard = INSTALL_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let home = home();
    // A valid marker with missing runtime files means the cache was damaged after installation.
    // Remove it so the installer cannot mistake the partial folder for a complete runtime.
    if starling_account::java::installed(runtime, &home) && validate_home(&home).is_err() {
        std::fs::remove_dir_all(&home)
            .map_err(|e| format!("Could not repair the Java runtime cache: {e}"))?;
    }
    starling_account::java::install(runtime, &home, progress, cancelled)?;
    validate_home(&home)?;
    Ok(home)
}

/// Whether the cached runtime has the core files needed by the Android JLI launcher.
pub(crate) fn installed() -> bool {
    let Some(runtime) = starling_account::java::android_runtime(std::env::consts::ARCH) else {
        return false;
    };
    let home = home();
    starling_account::java::installed(runtime, &home) && validate_home(&home).is_ok()
}

fn validate_home(home: &std::path::Path) -> Result<(), String> {
    for relative in ["release", "lib/libjli.so", "lib/modules"] {
        let path = home.join(relative);
        if !path.is_file() {
            return Err(format!(
                "The Java runtime is incomplete: {} is missing.",
                path.display()
            ));
        }
    }
    let vm = ["lib/server/libjvm.so", "lib/client/libjvm.so"];
    if !vm.iter().any(|relative| home.join(relative).is_file()) {
        return Err("The Java runtime has no Android JVM library.".into());
    }
    Ok(())
}

/// Build a command using the executable bundled in the APK's native library directory.
/// The Java runtime itself stays in app-private data and is loaded by libjli.so.
pub(crate) fn command() -> Result<Command, String> {
    let home = home();
    if !installed() {
        return Err("The Java runtime is not installed. Install it from Java Mode first.".into());
    }
    let library = crate::platform::library_dir()
        .ok_or("Android could not locate the app's native library folder.")?;
    let launcher = library.join("libstarling_java.so");
    if !launcher.is_file() {
        return Err("This APK has no Android Java launcher. Update the app and try again.".into());
    }
    let temp = horizon_client::logging::private_home().join("java-runtime/tmp");
    std::fs::create_dir_all(&temp)
        .map_err(|e| format!("Could not create Java's temporary folder: {e}"))?;
    let mut command = Command::new(launcher);
    command
        .env("STARLING_JAVA_HOME", &home)
        .env("JAVA_HOME", &home)
        .env(
            "LD_LIBRARY_PATH",
            format!("{}:{}", home.join("lib").display(), library.display()),
        )
        .env("TMPDIR", temp)
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .env_remove("JDK_JAVA_OPTIONS");
    Ok(command)
}

/// Run the bundled Java launcher once and return its version line.
/// This is the first on-device acceptance check before attempting to start Minecraft.
pub(crate) fn probe() -> Result<String, String> {
    let output = command()?
        .arg("-version")
        .output()
        .map_err(|e| format!("Could not start the Android Java runtime: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(format!(
            "The Android Java runtime test failed ({}): {}",
            output.status,
            text.trim()
        ));
    }
    let line = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Java started, but did not report its version.")
        .trim()
        .to_owned();
    if !line.contains("\"25") && !line.contains("25.") {
        return Err(format!("Expected Java 25, but the runtime reported: {line}"));
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_is_kept_in_private_app_storage() {
        let private = std::path::Path::new("/data/user/0/example/files");
        assert_eq!(
            private.join(RUNTIME_FOLDER),
            private.join("java-runtime/jre25")
        );
    }

    #[test]
    fn incomplete_runtime_is_rejected() {
        let root = std::env::temp_dir().join(format!(
            "starling-java-runtime-validation-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert!(validate_home(&root).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
