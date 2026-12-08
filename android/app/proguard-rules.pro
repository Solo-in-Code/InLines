# JNA + UniFFI generated bindings use reflection.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class app.inlines.core.** { *; }
-dontwarn java.awt.**
