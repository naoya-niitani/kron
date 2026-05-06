import eslint from '@eslint/js';
import tseslint from 'typescript-eslint';
import eslintConfigPrettier from 'eslint-config-prettier';

export default tseslint.config(
  eslint.configs.recommended,
  ...tseslint.configs.recommended,
  eslintConfigPrettier, // Prettierと競合するESLintのルールをオフにする
  {
    ignores: ['**/dist/**', 'target/**', 'node_modules/**', 'tools/**/*.mjs'],
  },
  {
    rules: {
      // 必要に応じてルールをカスタマイズ（例：console.logを警告にする等）
      '@typescript-eslint/no-explicit-any': 'warn',
      '@typescript-eslint/no-unused-vars': ['warn', { argsIgnorePattern: '^_' }],
    },
  },
);
