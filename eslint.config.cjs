const vue = require('eslint-plugin-vue')
const ts = require('@typescript-eslint/eslint-plugin')
const parser = require('@typescript-eslint/parser')
module.exports = [
  {
    ignores: [
      'node_modules/**',
      'dist/**',
      'target/**',
      'src-tauri/target/**',
      '**/*.d.ts',
      'src/bindings.ts',
      'src/generated/**',
    ],
  },
  ...vue.configs['flat/essential'],
  {
    files: ['**/*.{ts,vue}'],
    languageOptions: { parserOptions: { parser, ecmaVersion: 'latest', sourceType: 'module' } },
    plugins: { '@typescript-eslint': ts },
    rules: {
      'vue/multi-word-component-names': 'off',
      'no-var': 'error',
      'no-debugger': 'error',
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_', caughtErrorsIgnorePattern: '^_' },
      ],
    },
  },
  { files: ['**/*.ts'], languageOptions: { parser } },
]
