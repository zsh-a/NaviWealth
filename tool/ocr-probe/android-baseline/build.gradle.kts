plugins {
    id("com.android.application") version "8.9.2" apply false
    id("com.android.library") version "8.9.2" apply false
    id("org.jetbrains.kotlin.android") version "2.1.20" apply false
}

// Reuse the exact SDK source without touching its production build outputs.
project(":ppocr-sdk") {
    layout.buildDirectory.set(rootProject.layout.buildDirectory.dir("ppocr-sdk"))
}
