//! The optional Android Java runtimes shared by preparation and Java Edition instances.
//!
//! Runtime archives are verified by starling-account and live in app-private storage. The APK's
//! launcher executable remains in nativeLibraryDir: Android does not let an app execute arbitrary
//! binaries from its data directory.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

static INSTALL_LOCK: Mutex<()> = Mutex::new(());

fn private_home() -> PathBuf {
    horizon_client::logging::private_home()
}

fn runtime_home(private: &Path, major: u32) -> PathBuf {
    private.join(format!("java-runtime/jre{major}"))
}

/// The app-private folder holding a particular Java major.
pub(crate) fn home_for_major(major: u32) -> Result<PathBuf, String> {
    if major == 8 {
        return Err(
            "Java 8 needs an unpack200 step that is not included yet. Older Minecraft versions currently use the Java 17 fallback.".into()
        );
    }
    if starling_account::java::android_runtime_for_major(major, std::env::consts::ARCH).is_none() {
        return Err(format!(
            "Java {major} is not available for this Android architecture ({}).",
            std::env::consts::ARCH
        ));
    }
    Ok(runtime_home(&private_home(), major))
}

/// Choose the Android runtime for a Minecraft release. Mojang's version JSON
/// javaVersion.majorVersion takes precedence; older manifests use the version-string fallback.
pub(crate) fn major_for_minecraft_version(
    minecraft_version: &str,
    manifest_major: Option<u32>,
) -> Result<u32, String> {
    let major = starling_account::java::runtime_major_for_minecraft_version(
        minecraft_version,
        manifest_major,
    )
    .ok_or_else(|| {
        format!(
            "No supported Android Java runtime matches Minecraft {minecraft_version} (required Java: {}).",
            manifest_major.map_or_else(|| "unknown".to_owned(), |value| value.to_string())
        )
    })?;
    if starling_account::java::android_runtime_for_major(major, std::env::consts::ARCH).is_none() {
        return Err(format!(
            "Java {major} is not available for this Android architecture ({}).",
            std::env::consts::ARCH
        ));
    }
    Ok(major)
}

/// Install the runtime selected for an official Minecraft version manifest.
pub(crate) fn install_for_minecraft_version(
    minecraft_version: &str,
    manifest_major: Option<u32>,
    progress: &dyn Fn(u64, u64),
    cancelled: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    let major = major_for_minecraft_version(minecraft_version, manifest_major)?;
    install_for_major(major, progress, cancelled)
}

/// Download and unpack the Java 25 runtime used by Starling's preparation step.
pub(crate) fn install(
    progress: &dyn Fn(u64, u64),
    cancelled: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    install_for_major(25, progress, cancelled)
}

/// Download and unpack a Java runtime for this device's ABI, verifying the pinned SHA-256.
/// A single lock prevents two runtime archives from being unpacked at the same time.
pub(crate) fn install_for_major(
    major: u32,
    progress: &dyn Fn(u64, u64),
    cancelled: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    let runtime = starling_account::java::android_runtime_for_major(major, std::env::consts::ARCH)
        .ok_or_else(|| {
            format!(
                "Java {major} is not available for this Android architecture ({}).",
                std::env::consts::ARCH
            )
        })?;
    let _guard = INSTALL_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let home = runtime_home(&private_home(), major);
    // A valid marker with missing runtime files means the cache was damaged after installation.
    // Remove it so the installer cannot mistake the partial folder for a complete runtime.
    if starling_account::java::installed(runtime, &home) && validate_home(&home, major).is_err() {
        std::fs::remove_dir_all(&home)
            .map_err(|e| format!("Could not repair the Java {major} runtime cache: {e}"))?;
    }
    starling_account::java::install(runtime, &home, progress, cancelled)?;
    validate_home(&home, major)?;
    Ok(home)
}

/// Whether a complete, verified runtime of this Java major is cached.
pub(crate) fn installed_for_major(major: u32) -> bool {
    if major == 8 {
        return false;
    }
    let Some(runtime) =
        starling_account::java::android_runtime_for_major(major, std::env::consts::ARCH)
    else {
        return false;
    };
    let home = private_home().join(format!("java-runtime/jre{major}"));
    starling_account::java::installed(runtime, &home) && validate_home(&home, major).is_ok()
}

/// Whether the Java 25 preparation runtime is cached.
pub(crate) fn installed() -> bool {
    installed_for_major(25)
}

const JLI_CANDIDATES: &[&str] = &[
    "lib/libjli.so",
    "lib/jli/libjli.so",
    "lib/arm/jli/libjli.so",
    "lib/arm/libjli.so",
    "lib/aarch64/jli/libjli.so",
    "lib/aarch64/libjli.so",
    "lib/amd64/jli/libjli.so",
    "lib/amd64/libjli.so",
    "lib/x86/jli/libjli.so",
    "lib/x86/libjli.so",
    "lib/i386/jli/libjli.so",
    "lib/i386/libjli.so",
    "lib/x86_64/jli/libjli.so",
    "lib/x86_64/libjli.so",
    "jre/lib/arm/jli/libjli.so",
    "jre/lib/aarch64/jli/libjli.so",
    "jre/lib/amd64/jli/libjli.so",
    "jre/lib/x86/jli/libjli.so",
    "jre/lib/i386/jli/libjli.so",
    "jre/lib/x86_64/jli/libjli.so",
];

const JVM_CANDIDATES: &[&str] = &[
    "lib/server/libjvm.so",
    "lib/client/libjvm.so",
    "lib/arm/server/libjvm.so",
    "lib/arm/client/libjvm.so",
    "lib/aarch64/server/libjvm.so",
    "lib/aarch64/client/libjvm.so",
    "lib/amd64/server/libjvm.so",
    "lib/amd64/client/libjvm.so",
    "lib/x86/server/libjvm.so",
    "lib/x86/client/libjvm.so",
    "lib/i386/server/libjvm.so",
    "lib/i386/client/libjvm.so",
    "lib/x86_64/server/libjvm.so",
    "lib/x86_64/client/libjvm.so",
    "jre/lib/arm/server/libjvm.so",
    "jre/lib/arm/client/libjvm.so",
    "jre/lib/aarch64/server/libjvm.so",
    "jre/lib/aarch64/client/libjvm.so",
    "jre/lib/amd64/server/libjvm.so",
    "jre/lib/amd64/client/libjvm.so",
    "jre/lib/x86/server/libjvm.so",
    "jre/lib/x86/client/libjvm.so",
    "jre/lib/i386/server/libjvm.so",
    "jre/lib/i386/client/libjvm.so",
    "jre/lib/x86_64/server/libjvm.so",
    "jre/lib/x86_64/client/libjvm.so",
];

const JAVA8_CLASSLIB_CANDIDATES: &[&str] = &[
    "lib/rt.jar",
    "jre/lib/rt.jar",
    "lib/arm/rt.jar",
    "lib/aarch64/rt.jar",
    "lib/amd64/rt.jar",
    "lib/x86/rt.jar",
    "lib/i386/rt.jar",
    "lib/x86_64/rt.jar",
    "jre/lib/arm/rt.jar",
    "jre/lib/aarch64/rt.jar",
    "jre/lib/amd64/rt.jar",
    "jre/lib/x86/rt.jar",
    "jre/lib/i386/rt.jar",
    "jre/lib/x86_64/rt.jar",
];

fn contains_any_file(home: &Path, candidates: &[&str]) -> bool {
    candidates.iter().any(|relative| home.join(relative).is_file())
}

fn validate_home(home: &Path, major: u32) -> Result<(), String> {
    if !home.join("release").is_file() {
        return Err("The Java runtime is incomplete: release metadata is missing.".into());
    }
    if !contains_any_file(home, JLI_CANDIDATES) {
        return Err("The Java runtime has no supported libjli.so launcher.".into());
    }
    if !contains_any_file(home, JVM_CANDIDATES) {
        return Err("The Java runtime has no Android JVM library.".into());
    }
    let has_class_library = if major >= 9 {
        home.join("lib/modules").is_file()
    } else {
        contains_any_file(home, JAVA8_CLASSLIB_CANDIDATES)
    };
    if !has_class_library {
        return Err(format!(
            "The Java {major} runtime has no {} class library.",
            if major >= 9 { "modules" } else { "rt.jar" }
        ));
    }
    Ok(())
}

/// Build a command using the executable bundled in the APK's native library directory.
/// The selected runtime stays in app-private data and is loaded by libjli.so.
pub(crate) fn command() -> Result<Command, String> {
    command_for_major(25)
}

fn library_search_paths(home: &Path, native_library: &Path) -> Vec<PathBuf> {
    let relative = [
        "lib",
        "lib/server",
        "lib/client",
        "lib/jli",
        "lib/arm",
        "lib/aarch64",
        "lib/arm64",
        "lib/amd64",
        "lib/x86",
        "lib/i386",
        "lib/x86_64",
        "lib/arm/jli",
        "lib/aarch64/jli",
        "lib/arm64/jli",
        "lib/amd64/jli",
        "lib/x86/jli",
        "lib/i386/jli",
        "lib/x86_64/jli",
        "lib/arm/server",
        "lib/arm/client",
        "lib/aarch64/server",
        "lib/aarch64/client",
        "lib/arm64/server",
        "lib/arm64/client",
        "lib/amd64/server",
        "lib/amd64/client",
        "lib/x86/server",
        "lib/x86/client",
        "lib/i386/server",
        "lib/i386/client",
        "lib/x86_64/server",
        "lib/x86_64/client",
        "jre/lib",
        "jre/lib/server",
        "jre/lib/client",
        "jre/lib/jli",
        "jre/lib/arm",
        "jre/lib/aarch64",
        "jre/lib/arm64",
        "jre/lib/amd64",
        "jre/lib/x86",
        "jre/lib/i386",
        "jre/lib/arm/jli",
        "jre/lib/aarch64/jli",
        "jre/lib/arm64/jli",
        "jre/lib/amd64/jli",
        "jre/lib/x86/jli",
        "jre/lib/i386/jli",
        "jre/lib/x86_64/jli",
        "jre/lib/x86_64",
        "jre/lib/arm/server",
        "jre/lib/arm/client",
        "jre/lib/aarch64/server",
        "jre/lib/aarch64/client",
        "jre/lib/arm64/server",
        "jre/lib/arm64/client",
        "jre/lib/amd64/server",
        "jre/lib/amd64/client",
        "jre/lib/x86/server",
        "jre/lib/x86/client",
        "jre/lib/i386/server",
        "jre/lib/i386/client",
        "jre/lib/x86_64/server",
        "jre/lib/x86_64/client",
    ];
    let mut paths = Vec::with_capacity(relative.len() + 1);
    for item in relative {
        let path = home.join(item);
        if path.is_dir() && !paths.contains(&path) {
            paths.push(path);
        }
    }
    if !paths.iter().any(|path| path == native_library) {
        paths.push(native_library.to_path_buf());
    }
    paths
}

pub(crate) fn command_for_major(major: u32) -> Result<Command, String> {
    let home = home_for_major(major)?;
    if !installed_for_major(major) {
        return Err(format!(
            "Java {major} is not installed. Install it from Java Mode first."
        ));
    }
    let library = crate::platform::library_dir()
        .ok_or("Android could not locate the app's native library folder.")?;
    let launcher = library.join("libstarling_java.so");
    if !launcher.is_file() {
        return Err("This APK has no Android Java launcher. Update the app and try again.".into());
    }
    let temp = private_home().join("java-runtime/tmp");
    std::fs::create_dir_all(&temp)
        .map_err(|e| format!("Could not create Java's temporary folder: {e}"))?;
    let search_paths = library_search_paths(&home, &library);
    let ld_library_path = std::env::join_paths(&search_paths)
        .map_err(|e| format!("Could not build Java's native library search path: {e}"))?;
    let mut command = Command::new(launcher);
    command
        .env("STARLING_JAVA_HOME", &home)
        .env("JAVA_HOME", &home)
        .env("LD_LIBRARY_PATH", ld_library_path)
        .env("TMPDIR", temp)
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .env_remove("JDK_JAVA_OPTIONS");
    Ok(command)
}

/// Run the Java 25 launcher once. This is the first on-device JVM acceptance check.
pub(crate) fn probe() -> Result<String, String> {
    probe_for_major(25)
}

/// Run the selected Android Java launcher and verify the runtime reports the expected major.
pub(crate) fn probe_for_major(major: u32) -> Result<String, String> {
    let output = command_for_major(major)?
        .arg("-version")
        .output()
        .map_err(|e| format!("Could not start the Android Java {major} runtime: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(format!(
            "The Android Java {major} runtime test failed ({}): {}",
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
    let actual = reported_major(&line);
    if actual != Some(major) {
        return Err(format!(
            "Expected Java {major}, but the runtime reported: {line}"
        ));
    }
    Ok(line)
}

fn reported_major(line: &str) -> Option<u32> {
    let version = line.split('"').nth(1)?;
    let mut parts = version.split('.');
    let first = parts.next()?.parse::<u32>().ok()?;
    if first == 1 {
        parts.next()?.split('_').next()?.parse().ok()
    } else {
        Some(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minecraft_runtime_selection_uses_manifest_and_architecture() {
        assert_eq!(major_for_minecraft_version("1.21.1", Some(25)).unwrap(), 25);
        assert_eq!(major_for_minecraft_version("1.20.4", None).unwrap(), 17);
        assert_eq!(major_for_minecraft_version("1.20.5", None).unwrap(), 21);
        assert_eq!(major_for_minecraft_version("1.16.5", None).unwrap(), 17);
        assert!(major_for_minecraft_version("26.1", Some(26)).is_err());
        assert!(major_for_minecraft_version("not-a-version", None).is_err());
    }

    #[test]
    fn runtime_is_kept_in_private_app_storage() {
        let private = Path::new("/data/user/0/example/files");
        assert_eq!(
            runtime_home(private, 25),
            private.join("java-runtime/jre25")
        );
        assert_eq!(
            runtime_home(private, 21),
            private.join("java-runtime/jre21")
        );
    }

    #[test]
    fn version_output_is_parsed_for_all_supported_generations() {
        assert_eq!(reported_major("openjdk version \"1.8.0_412\""), Some(8));
        assert_eq!(reported_major("openjdk version \"17.0.12\""), Some(17));
        assert_eq!(reported_major("openjdk version \"21.0.7\""), Some(21));
        assert_eq!(reported_major("openjdk version \"25.0.1\""), Some(25));
        assert_eq!(reported_major("not a Java version"), None);
    }

    fn touch(root: &Path, relative: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"test").unwrap();
    }

    #[test]
    fn modern_runtime_requires_modules_and_accepts_the_standard_jli_layout() {
        let root = std::env::temp_dir().join(format!(
            "starling-java-runtime-modern-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        touch(&root, "release");
        touch(&root, "lib/libjli.so");
        touch(&root, "lib/modules");
        touch(&root, "lib/server/libjvm.so");
        assert!(validate_home(&root, 21).is_ok());
        assert!(validate_home(&root, 25).is_ok());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn java8_runtime_accepts_legacy_rt_jar_and_arch_specific_jli_layout() {
        let root = std::env::temp_dir().join(format!(
            "starling-java-runtime-java8-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        touch(&root, "release");
        touch(&root, "lib/arm/jli/libjli.so");
        touch(&root, "jre/lib/arm/client/libjvm.so");
        touch(&root, "jre/lib/rt.jar");
        assert!(validate_home(&root, 8).is_ok());
        assert!(validate_home(&root, 17).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn incomplete_runtime_is_rejected() {
        let root = std::env::temp_dir().join(format!(
            "starling-java-runtime-validation-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert!(validate_home(&root, 25).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
