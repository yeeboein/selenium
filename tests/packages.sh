# Opens the installed app and the AppImage, and takes a picture of each. Run inside a screen, on Linux.
openbox & sleep 1
k=0
for a in "$(command -v Selenium || command -v selenium)" "$(ls "$PWD"/target/release/bundle/appimage/*.AppImage)"; do
  k=$((k + 1)); echo "opening $a"; "$a" & sleep 12
  pgrep -f -i selenium || exit 1
  import -window root "test-output/package-$k.png"; pkill -x -i selenium; sleep 2
done
python3 tests/lit.py test-output/package-1.png test-output/package-2.png
