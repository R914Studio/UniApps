// UniDown for Android phones: the iPhone app's twin, in Kotlin (Jetpack Compose),
// running the same Python extractors through Chaquopy. See README.md.
plugins {
    id("com.android.application") version "8.7.3" apply false
    id("org.jetbrains.kotlin.android") version "2.2.10" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.10" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.2.10" apply false
    id("com.chaquo.python") version "17.2.0" apply false
}
