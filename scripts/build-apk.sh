#!/bin/bash
# Builds dist/Dino.apk without Gradle. Needs the Android SDK and NDK, a JDK, and DINO_KEY (keystore) with DINO_KEY_PASS.
set -e
cd "$(dirname "$0")/.."
OUT=dist/Dino${DEBUG:+-debug}.apk # DEBUG=1: open to Chrome DevTools and run-as, never for release
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk} ABIS=${ABIS:-"arm64-v8a armeabi-v7a x86_64"}
NDK=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | head -1)} BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1) JAR=$(ls -d "$SDK"/platforms/android-36*/ | tail -1)android.jar
export JAVA_HOME=${JAVA_HOME:-"/Applications/Android Studio.app/Contents/jbr/Contents/Home"}; export PATH="$JAVA_HOME/bin:$PATH"
B=$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin) T=${CARGO_TARGET_DIR:-target}
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); IFS=. read -r a b c <<< "$V"
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; mkdir -p "$W/apk/lib" "$W/cls" "$W/gen" "$W/web" dist
for ABI in $ABIS; do
  case $ABI in arm64-v8a) t=aarch64-linux-android cc=$t;; armeabi-v7a) t=armv7-linux-androideabi cc=armv7a-linux-androideabi;; x86_64) t=x86_64-linux-android cc=$t;; esac
  u=$(echo $t | tr a-z- A-Z_)
  env "CARGO_TARGET_${u}_LINKER=$B/${cc}26-clang" "CARGO_TARGET_${u}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384" "CC_$t=$B/${cc}26-clang" "AR_$t=$B/llvm-ar" cargo build --release --locked --lib --target $t
  mkdir -p "$W/apk/lib/$ABI"; cp "$T/$t/release/libdino.so" "$W/apk/lib/$ABI/"; "$B/llvm-strip" "$W/apk/lib/$ABI/libdino.so"
done
get() { local f=~/.cache/dino/$(basename "$1"); mkdir -p ~/.cache/dino; [ -f "$f" ] || curl -fsSL -o "$f" "https://dl.google.com/dl/android/maven2/$1"; echo "$2  $f" | shasum -a 256 -c - >&2; echo "$f"; }
AAR=$(get androidx/webkit/webkit/1.15.0/webkit-1.15.0.aar "$(sed -n 's/^webkit //p' android/libs.sha256)")
ANN=$(get androidx/annotation/annotation-jvm/1.9.1/annotation-jvm-1.9.1.jar "$(sed -n 's/^annotation //p' android/libs.sha256)")
(cd "$W/web" && unzip -q "$AAR" classes.jar)
"$BT/aapt2" compile --dir android/res -o "$W/res.zip"
"$BT/aapt2" link ${DEBUG:+--debug-mode} -I "$JAR" --manifest android/AndroidManifest.xml --min-sdk-version 26 --target-sdk-version 36 --version-code $((a * 10000 + b * 100 + c)) --version-name "$V" --java "$W/gen" -o "$W/base.apk" "$W/res.zip"
javac -nowarn --release 17 -classpath "$JAR:$W/web/classes.jar:$ANN" -d "$W/cls" $(find android/src "$W/gen" -name '*.java') 2>&1 | grep -v '^Note' || true
(cd "$W/cls" && jar cf "$W/app.jar" .)
java -cp "$BT/lib/d8.jar" com.android.tools.r8.R8 --release --min-api 26 --lib "$JAR" --pg-conf android/keep.txt --output "$W/apk" "$W/app.jar" "$W/web/classes.jar" "$ANN"
(cd "$W/apk" && zip -q -9 "$W/base.apk" classes.dex && zip -q -0 -r "$W/base.apk" lib)
"$BT/zipalign" -f -P 16 4 "$W/base.apk" "$W/aligned.apk"
"$BT/apksigner" sign --ks "$DINO_KEY" --ks-pass env:DINO_KEY_PASS --out "$OUT" "$W/aligned.apk"
rm -f "$OUT.idsig"; "$BT/apksigner" verify --print-certs "$OUT" | head -2; ls -la "$OUT"
