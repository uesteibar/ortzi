# The app icon

- **The icon is the owner's picture: a white cloud with two eyes in a blue sky.** It replaces the ring that held the place on both apps. The colour stands in the icon only; the app stays neutral.
- **On the Mac it is a rounded square of 824 px in 1024 px, with a soft shadow in the file.** This is Apple's grid, so it has the size of its neighbours in the Dock. All files in `desktop/app/icons/` come from one 1024 px picture (the largest in `icon.icns`) through `tauri icon`.
- **On Android the sky and the cloud are two layers.** The launcher cuts the shape, so the picture has no edge of its own, and the sky goes on past what the shape shows. The cloud stays inside the safe circle of 66 dp.
- **A themed icon on Android is the outline of the cloud, with the eyes as holes.** The picture itself would be one flat blot in one colour.
