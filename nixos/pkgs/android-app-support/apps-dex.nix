# The Pixel's apps, listed and drawn on the Pixel itself
# (java/ here). It is compiled against stubs of the few
# Android classes it calls, written here, rather than the SDK's
# android.jar, which is Google's; the stubs only give javac the names,
# and Android's own classes answer them on the phone.
{
  stdenvNoCC,
  fetchurl,
  jdk21_headless,
}:

let
  # D8, the compiler from Java's class files to Android's dex, from R8
  # (BSD-3-Clause), as Google publishes it on its Maven repository.
  r8 = fetchurl {
    url = "https://dl.google.com/android/maven2/com/android/tools/r8/8.13.25/r8-8.13.25.jar";
    hash = "sha256-DU8vaMT8vJQ07/Ei9B/rb7HZjv0vqlMM7Bq6yrHOoD0=";
  };
in
stdenvNoCC.mkDerivation {
  pname = "android-app-support-apps";
  version = "1";
  src = ./.;
  nativeBuildInputs = [ jdk21_headless ];
  buildPhase = ''
    mkdir stubs-classes classes dex
    javac --release 11 -d stubs-classes $(find stubs -name '*.java')
    javac --release 11 -cp stubs-classes -d classes java/org/losos/android/Apps.java
    java -cp ${r8} com.android.tools.r8.D8 --release --min-api 30 --output dex \
      $(find classes -name '*.class')
  '';
  installPhase = ''
    install -Dm0644 dex/classes.dex $out
  '';
}
