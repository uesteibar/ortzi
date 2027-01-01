# What R8 must leave alone in a release. A rule that is missing fails only in the shrunk build:
# `just android-shrunk-test` runs the phone tests on it.

# Names stay as they are: a stack trace of a release names its classes and methods. Line numbers still
# need that build's mapping file.
-dontobfuscate

# JNA: libjnidispatch looks up its classes and members by name.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
# It also has helpers for AWT, which Android does not have.
-dontwarn java.awt.**

# The UniFFI bindings of the core: JNA reads their functions, structures and callbacks by name.
-keep class uniffi.** { *; }
