# JNA and the generated bindings of the Rust core are reached by reflection.
-dontwarn java.awt.**
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class de.hugin.bridge.** { *; }
