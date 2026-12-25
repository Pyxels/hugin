# JNA and the generated bindings of the Rust core are reached by reflection.
-dontwarn java.awt.**
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class de.hugin.bridge.** { *; }
# The steps of a feedback report name the screens by their class.
-keepnames class * implements de.hugin.app.Page
