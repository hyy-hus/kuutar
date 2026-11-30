import { defineConfig } from "@vite-pwa/assets-generator/config";

/**
 * Generates favicon.ico and the PWA / Apple home screen icons next to
 * `public/app-icon.svg`, copied there from `icon/` by `pnpm icons` (commit the output).
 * `favicon.svg` is copied from `icon/` as is.
 *
 * BACKGROUND must match the background rect in `icon/app-icon.svg`; it fills
 * the padding around the source image.
 */
const BACKGROUND = "#171717";

const padded = { padding: 0.3, resizeOptions: { background: BACKGROUND } };

export default defineConfig({
	headLinkOptions: { preset: "2023" },
	preset: {
		// The source already has its own full-bleed background, so no padding.
		transparent: {
			sizes: [64, 192, 512],
			favicons: [[32, "favicon.ico"]],
			padding: 0,
		},
		maskable: { sizes: [512], ...padded },
		apple: { sizes: [180], ...padded },
	},
	images: ["public/app-icon.svg"],
});
