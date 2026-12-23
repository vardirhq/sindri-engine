// Sindri Mobile's Android app. The native half is the `sindri-mobile` crate in
// `mobile/native`, built by the app's `buildRustLibrary` task.
pluginManagement {
    repositories {
        google()
        // Google's copy of Maven Central, asked first: Central itself turns
        // shared CI machines away with "429 Too Many Requests".
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
    }
}

rootProject.name = "sindri-mobile"
include(":app")
