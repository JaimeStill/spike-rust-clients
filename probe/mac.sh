sw_vers; xcrun --show-sdk-version; ls /Applications | grep Xcode
echo secret > ~/probe-secret; python3 -m http.server 8765 --bind 127.0.0.1 >/dev/null 2>&1 & sleep 2
for sdk in $(xcrun --sdk macosx --show-sdk-path) $(ls -d /Applications/Xcode_2[67]*.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX2?.?.sdk 2>/dev/null | sort -u); do
  echo "=== linked with $sdk"; clang -w -isysroot "$sdk" -o mac probe/mac.c || continue
  for mode in none named source; do rm -f ~/probe-new; echo "== $mode"; echo x | ./mac $mode 8765; echo "  ended with $?"; done
done
kill %1
