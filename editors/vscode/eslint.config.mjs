import js from "@eslint/js";
import tseslint from "typescript-eslint";

export default tseslint.config(
	{
		ignores: [
			".vscode-test/**",
			"dist/**",
			"node_modules/**",
			"out/**",
			"*.vsix",
		],
	},
	js.configs.recommended,
	tseslint.configs.recommendedTypeChecked,
	tseslint.configs.stylisticTypeChecked,
	{
		languageOptions: {
			parserOptions: {
				projectService: true,
				tsconfigRootDir: import.meta.dirname,
			},
		},
		rules: {
			"@typescript-eslint/restrict-template-expressions": [
				"error",
				{ allowNumber: true },
			],
		},
	},
	{
		files: ["src/test/**/*.test.ts"],
		rules: { "@typescript-eslint/no-floating-promises": "off" },
	},
	{
		files: ["*.mjs"],
		extends: [tseslint.configs.disableTypeChecked],
		languageOptions: {
			globals: { console: "readonly", process: "readonly" },
		},
	},
);
