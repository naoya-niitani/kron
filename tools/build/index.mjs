import { execSync } from 'child_process';
import { copyFileSync, writeFileSync } from 'fs';
import dotenv from 'dotenv';
import path from 'path';

dotenv.config();

console.log('🏗️ Starting build process...');

try {
  // 1. GAS用コードのバンドル (esbuild)
  console.log('📦 Bundling Cloud (GAS) layer...');
  execSync('pnpm --filter @kron/cloud run build', { stdio: 'inherit' });

  // 2. マニフェストファイルのコピー
  console.log('📄 Copying appsscript.json...');
  copyFileSync(
    path.resolve('cloud/src/gas/appsscript.json'),
    path.resolve('cloud/dist/appsscript.json'),
  );

  // 3. .clasp.json の自動生成
  console.log('🔧 Generating .clasp.json...');
  const scriptId = process.env.GAS_SCRIPT_ID;
  if (!scriptId || scriptId === 'your-script-id-here') {
    console.warn('⚠️ [WARN] GAS_SCRIPT_ID is not set in .env. Deployment will fail.');
  } else {
    const claspConfig = {
      scriptId: scriptId,
      rootDir: 'cloud/dist',
    };
    writeFileSync('.clasp.json', JSON.stringify(claspConfig, null, 2));
  }

  console.log('✅ Build completed successfully!');
} catch (error) {
  console.error('❌ Build failed:', error.message);
  process.exit(1);
}
