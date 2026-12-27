import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { networkInterfaces } from 'node:os';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

const root = fileURLToPath(new URL('..', import.meta.url));
const lan = process.env.KALA_LAN === '1';
/** `kala_server` yang dinyalakan `cargo xtask dev`. */
const relay = process.env.KALA_RELAY ?? '127.0.0.1:5174';

/** Browser hanya membuka WebGPU lewat HTTPS, jadi ponsel di jaringan lokal butuh sertifikat sementara. */
function certificate() {
  const folder = `${root}target/cert`;
  const [key, cert] = [`${folder}/key.pem`, `${folder}/cert.pem`];
  if (!existsSync(cert)) {
    mkdirSync(folder, { recursive: true });
    const addresses = Object.values(networkInterfaces()).flat().filter((item) => item?.family === 'IPv4');
    const names = ['DNS:localhost', ...addresses.map((item) => `IP:${item.address}`)].join(',');
    const request = ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '30', '-subj', '/CN=Kala dev'];
    execFileSync('openssl', [...request, '-addext', `subjectAltName=${names}`, '-keyout', key, '-out', cert], {
      stdio: 'ignore',
    });
  }
  return { key: readFileSync(key), cert: readFileSync(cert) };
}

/** Menerima hasil mode ukur `?report` dan menyimpannya di target/reports/. Hanya ada di server pengembang. */
const reports = {
  name: 'kala-reports',
  configureServer(server) {
    server.middlewares.use('/__report', (request, response) => {
      const chunks = [];
      let size = 0;
      request.on('data', (chunk) => {
        size += chunk.length;
        if (size > 16e6) request.destroy();
        else chunks.push(chunk);
      });
      request.on('end', () => {
        try {
          const { label, screenshot, ...report } = JSON.parse(Buffer.concat(chunks).toString());
          const name = String(label).replace(/[^a-z0-9-]/gi, '').slice(0, 60) || 'tanpa-nama';
          mkdirSync(`${root}target/reports`, { recursive: true });
          writeFileSync(`${root}target/reports/${name}.json`, `${JSON.stringify(report, null, 2)}\n`);
          if (screenshot) {
            writeFileSync(`${root}target/reports/${name}.png`, Buffer.from(screenshot.split(',')[1], 'base64'));
          }
          server.config.logger.info(`laporan ${name}: ${JSON.stringify(report)}`);
          response.statusCode = 204;
        } catch (error) {
          server.config.logger.error(`laporan rusak: ${error}`);
          response.statusCode = 400;
        }
        response.end();
      });
    });
  },
};

export default defineConfig(({ command }) => ({
  base: './',
  plugins: [reports],
  worker: { format: 'es' },
  build: { outDir: '../dist', emptyOutDir: true, target: 'es2023' },
  server: {
    port: 5173,
    strictPort: true,
    host: lan ? true : 'localhost',
    fs: { allow: [root] },
    proxy: { '/ws': { target: `ws://${relay}`, ws: true } },
    ...(lan && command === 'serve' ? { https: certificate() } : {}),
  },
}));
