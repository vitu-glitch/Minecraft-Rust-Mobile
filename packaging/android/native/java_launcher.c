/*
 * Starling's Android Java and javac launchers. They are packaged in the APK's native library
 * folder because Android only permits app executables from nativeLibraryDir. The Java runtime
 * itself is downloaded on demand into app-private storage, verified by SHA-256, and started
 * through its own libjli.so.
 */
#include <dlfcn.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef int (*jli_launch)(int argc, char **argv, int jargc, const char **jargv, int appclassc,
                          const char **appclassv, const char *fullversion, const char *dotversion,
                          const char *pname, const char *lname, unsigned char javaargs,
                          unsigned char cpwildcard, unsigned char javaw, int ergo);

static void *open_library(const char *path) {
    void *library = dlopen(path, RTLD_NOW | RTLD_GLOBAL);
    if (library == NULL) {
        fprintf(stderr, "starling java: %s: %s\n", path, dlerror());
    }
    return library;
}

/* OpenJDK 9+ and Java 8 Android builds use different JLI layouts. */
static void *open_runtime_jli(const char *home, char *path, size_t capacity) {
    static const char *candidates[] = {
        "lib/libjli.so",
        "lib/jli/libjli.so",
        "lib/arm/jli/libjli.so",
        "lib/arm/libjli.so",
        "lib/aarch64/jli/libjli.so",
        "lib/aarch64/libjli.so",
        "lib/arm64/jli/libjli.so",
        "lib/arm64/libjli.so",
        "lib/amd64/jli/libjli.so",
        "lib/amd64/libjli.so",
        "lib/x86/jli/libjli.so",
        "lib/x86/libjli.so",
        "lib/i386/jli/libjli.so",
        "lib/i386/libjli.so",
        "lib/x86_64/jli/libjli.so",
        "lib/x86_64/libjli.so",
        "jre/lib/jli/libjli.so",
        "jre/lib/arm/jli/libjli.so",
        "jre/lib/arm/libjli.so",
        "jre/lib/aarch64/jli/libjli.so",
        "jre/lib/aarch64/libjli.so",
        "jre/lib/arm64/jli/libjli.so",
        "jre/lib/arm64/libjli.so",
        "jre/lib/amd64/jli/libjli.so",
        "jre/lib/amd64/libjli.so",
        "jre/lib/x86/jli/libjli.so",
        "jre/lib/x86/libjli.so",
        "jre/lib/i386/jli/libjli.so",
        "jre/lib/i386/libjli.so",
        "jre/lib/x86_64/jli/libjli.so",
        "jre/lib/x86_64/libjli.so",
    };
    size_t count = sizeof(candidates) / sizeof(candidates[0]);
    for (size_t i = 0; i < count; ++i) {
        int written = snprintf(path, capacity, "%s/%s", home, candidates[i]);
        if (written < 0 || (size_t)written >= capacity) {
            continue;
        }
        if (access(path, R_OK) == 0) {
            return open_library(path);
        }
    }
    fprintf(stderr, "starling java: no supported libjli.so was found under %s\n", home);
    return NULL;
}

/* JLI_Launch's version strings must describe the selected runtime, not the APK's build JDK. */
static int read_runtime_version(const char *home, char *version, size_t capacity,
                                char *dotversion, size_t dotcapacity) {
    char release_path[PATH_MAX];
    int written = snprintf(release_path, sizeof(release_path), "%s/release", home);
    if (written < 0 || (size_t)written >= sizeof(release_path)) {
        return 0;
    }
    FILE *release = fopen(release_path, "r");
    if (release == NULL) {
        fprintf(stderr, "starling java: cannot read %s\n", release_path);
        return 0;
    }
    char line[512];
    int found = 0;
    while (fgets(line, sizeof(line), release) != NULL) {
        const char *key = "JAVA_VERSION=";
        size_t key_length = strlen(key);
        if (strncmp(line, key, key_length) != 0) {
            continue;
        }
        const char *start = line + key_length;
        if (*start == '"') {
            ++start;
        }
        const char *end = strchr(start, '"');
        if (end == NULL) {
            end = start + strcspn(start, "\r\n");
        }
        size_t length = (size_t)(end - start);
        if (length == 0 || length >= capacity) {
            break;
        }
        memcpy(version, start, length);
        version[length] = '\0';

        const char *dot_end;
        if (strncmp(version, "1.", 2) == 0) {
            const char *second_dot = strchr(version + 2, '.');
            dot_end = second_dot != NULL ? second_dot : version + strlen(version);
        } else {
            const char *first_dot = strchr(version, '.');
            dot_end = first_dot != NULL ? first_dot : version + strlen(version);
        }
        size_t dot_length = (size_t)(dot_end - version);
        if (dot_length == 0 || dot_length >= dotcapacity) {
            break;
        }
        memcpy(dotversion, version, dot_length);
        dotversion[dot_length] = '\0';
        found = 1;
        break;
    }
    fclose(release);
    if (!found) {
        fprintf(stderr, "starling java: JAVA_VERSION is missing from %s\n", release_path);
    }
    return found;
}

int main(int argc, char **argv) {
    const char *home = getenv("STARLING_JAVA_HOME");
    if (home == NULL || home[0] == '\0') {
        fprintf(stderr, "starling java: STARLING_JAVA_HOME is not set\n");
        return 2;
    }

    char path[PATH_MAX];
    /* libc++_shared.so is beside this program; load it before the JRE's dependent libraries. */
    ssize_t length = readlink("/proc/self/exe", path, sizeof(path) - 1);
    if (length <= 0) {
        fprintf(stderr, "starling java: cannot find its own folder\n");
        return 2;
    }
    path[length] = '\0';
    char *slash = strrchr(path, '/');
    if (slash == NULL || (size_t)(slash - path) + sizeof("/libc++_shared.so") > sizeof(path)) {
        return 2;
    }
    strcpy(slash, "/libc++_shared.so");
    if (open_library(path) == NULL) {
        return 2;
    }

    char version[128];
    char dotversion[64];
    if (!read_runtime_version(home, version, sizeof(version), dotversion, sizeof(dotversion))) {
        return 2;
    }

    void *jli = open_runtime_jli(home, path, sizeof(path));
    if (jli == NULL) {
        return 2;
    }
    jli_launch launch = (jli_launch)dlsym(jli, "JLI_Launch");
    if (launch == NULL) {
        fprintf(stderr, "starling java: %s has no JLI_Launch\n", path);
        return 2;
    }

#ifdef JAVAC
    /* Preparation uses Java 25's compiler module; this is not the Java 8 game launcher. */
    static const char *javac_args[] = {"-J-ms8m", "-m", "jdk.compiler/com.sun.tools.javac.Main"};
    return launch(argc, argv, 3, javac_args, 0, NULL, version, dotversion, "javac", "javac", 1, 1, 0, 0);
#else
    return launch(argc, argv, 0, NULL, 0, NULL, version, dotversion, "java", "java", 0, 1, 0, 0);
#endif
}
