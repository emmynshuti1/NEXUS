import hooks from 'eslint-plugin-react-hooks'
import ts from 'typescript-eslint'
export default ts.config({ ignores: ['dist', 'src-tauri', 'release', 'src/assets'] }, ...ts.configs.recommended, {
  files: ['**/*.{ts,tsx}'],
  plugins: { 'react-hooks': hooks },
  rules: { 'react-hooks/rules-of-hooks': 'error', 'react-hooks/exhaustive-deps': 'warn', '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', varsIgnorePattern: '^_' }], '@typescript-eslint/no-unused-expressions': 'off' },
}, { files: ['tests/visual/fixture.js'], rules: { '@typescript-eslint/no-unused-expressions': 'off' } })
