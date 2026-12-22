# YTM Mobile (Android prototype)

Search YouTube Music and play a song, also with the screen off. Android 9 or newer.
The search and stream code is adapted from [Aeri / ytm-rs](https://github.com/grapedjuice/ytm-rs), GPL-3.0.
Unofficial: not affiliated with YouTube or Google, or with the Aeri project.

## Get the APK (no Android Studio needed)

1. On github.com, create a new empty repository.
2. Unzip this project and upload **everything inside it**, including the `.github` folder.
   With git:

       git init -b main
       git add .
       git commit -m "Android prototype"
       git remote add origin https://github.com/YOUR-NAME/YOUR-REPO.git
       git push -u origin main

3. Open the repository's **Actions** tab and wait for **Build APK** to finish.
4. Open that run and download **ytm-mobile-apk** under Artifacts.
5. Unzip it, copy `app-debug.apk` to your phone, open it and allow the install.

Each build is signed with a fresh debug key, so uninstall the old app before installing a new one.

### Building locally

The app needs the Rust core (`libytmcore.so`), so install Rust, the Android NDK and
`cargo-ndk`. From `core/`, build it into the app first:

    cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -P 28 -o ../app/src/main/jniLibs build --release --locked

Then run `./gradlew :app:assembleDebug` (or just let GitHub Actions do both steps).

## Not done yet

Downloads, and changing the library from inside the app (liking songs, adding or editing
playlists).
