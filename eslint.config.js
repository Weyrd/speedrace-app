import reactHooks from "eslint-plugin-react-hooks";
import tseslint from "typescript-eslint";

const only = (files, regex, message) => ({
  files,
  rules: {
    "no-restricted-imports": ["error", { patterns: [{ regex, message }] }],
  },
});

export default tseslint.config(
  {
    files: ["src/**/*.{ts,tsx}"],
    languageOptions: {
      parser: tseslint.parser,
      parserOptions: { projectService: true },
    },
    plugins: {
      "@typescript-eslint": tseslint.plugin,
      "react-hooks": reactHooks,
    },
    rules: {
      "react-hooks/rules-of-hooks": "error",
      "react-hooks/exhaustive-deps": "error",
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/switch-exhaustiveness-check": "error",
    },
  },
  only(
    ["src/{core,models,components,hooks,lib}/**"],
    "/modules/",
    "Shared code never imports a module.",
  ),
  only(["src/modules/**"], "^\\.\\./[a-z]", "Compose modules in App.tsx."),
  only(
    ["src/modules/race/**"],
    "^\\.\\./(?!stream/)[a-z]",
    "race only imports stream.",
  ),
  only(
    ["src/modules/window/**"],
    "^\\.\\./(?!settings/)[a-z]",
    "window only imports settings.",
  ),
);
