export default {
  extends: ['@commitlint/config-conventional'],
  rules: {
    // プレフィックスの指定 (feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert)
    'type-enum': [
      2,
      'always',
      [
        'feat', // 新機能
        'fix', // バグ修正
        'docs', // ドキュメントのみの変更
        'style', // フォーマットの変更（コードの動作に影響しない）
        'refactor', // リファクタリング
        'perf', // パフォーマンス改善
        'test', // テストコードの追加・修正
        'chore', // ビルドプロセスやツール等の変更
        'ci', // CI/CD設定の変更
      ],
    ],
    // タイトルの大文字小文字の制限をオフ（日本語を許可するため）
    'subject-case': [0],
  },
};
