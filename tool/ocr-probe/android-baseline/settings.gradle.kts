pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "NaviWealthOcrBaseline"
include(":app", ":ppocr-sdk")
project(":ppocr-sdk").projectDir = file("../../../third_party/paddleocr-android")
