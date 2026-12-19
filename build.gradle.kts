// Top-level build file where you can add configuration options common to all sub-projects/modules.
plugins {
    id("com.android.application") version "8.10.1" apply false
    id("com.android.library") version "8.10.1" apply false
    id("org.jetbrains.kotlin.android") version "2.4.10" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.10" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.4.10" apply false
    id("org.jetbrains.kotlin.jvm") version "2.4.10" apply false
    id("org.jetbrains.kotlin.multiplatform") version "2.4.10" apply false
    id("org.jetbrains.compose") version "1.12.2" apply false
}

// Connected Android tests can uninstall the target package and erase its data.
// Require an explicit opt-in after choosing an isolated device with no user data.
gradle.taskGraph.whenReady {
    val connectedTests = allTasks.any { it.name.matches(Regex("connected.*AndroidTest", RegexOption.IGNORE_CASE)) }
    val optedIn = providers.gradleProperty("allowDeviceTestDataLoss").orNull == "true"
    if (connectedTests && !optedIn) {
        throw GradleException("Connected Android tests may uninstall the app and erase data. Use an isolated device and pass -PallowDeviceTestDataLoss=true only after verifying it contains no user data.")
    }
}
