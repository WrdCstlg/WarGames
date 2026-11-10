import tseslint from "typescript-eslint";
import boundaries from "eslint-plugin-boundaries";

export default [
  {
    ignores: [
      "**/dist/**",
      "**/node_modules/**",
      "**/target/**",
      "packages/schemas/ts/generated/**"
    ]
  },
  ...tseslint.configs.recommended,
  {
    files: ["packages/*/src/**/*.{ts,tsx}", "packages/*/ts/**/*.{ts,tsx}"],
    plugins: {
      boundaries
    },
    settings: {
      "boundaries/include": ["packages/*/src/**/*.{ts,tsx}", "packages/*/ts/**/*.{ts,tsx}"],
      "boundaries/elements": [
        {
          type: "ring0-schemas",
          pattern: "packages/schemas/**"
        },
        {
          type: "ring3-symbology",
          pattern: "packages/symbology-msdl/**"
        },
        {
          type: "ring3-ui",
          pattern: "packages/ui-client/**"
        }
      ]
    },
    rules: {
      "@typescript-eslint/no-unused-vars": ["error", { "argsIgnorePattern": "^_" }],
      "boundaries/element-types": [
        "error",
        {
          default: "disallow",
          rules: [
            {
              from: ["ring0-schemas"],
              allow: ["ring0-schemas"]
            },
            {
              from: ["ring3-symbology"],
              allow: ["ring0-schemas", "ring3-symbology"]
            },
            {
              from: ["ring3-ui"],
              allow: ["ring0-schemas", "ring3-symbology", "ring3-ui"]
            }
          ]
        }
      ]
    }
  }
];
