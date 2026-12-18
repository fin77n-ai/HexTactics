import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

const __dirname = path.dirname(fileURLToPath(import.meta.url));

function serveStaticDir(prefix: string, rootDir: string) {
  return (req: { url?: string }, res: { setHeader: (k: string, v: string) => void; end: (b: Buffer) => void }, next: () => void) => {
    const reqUrl = (req.url || '').split('?')[0];
    if (!reqUrl.startsWith(prefix)) {
      next();
      return;
    }
    const rel = reqUrl.slice(prefix.length).replace(/^\/+/, '');
    const full = path.resolve(rootDir, rel);
    if (!full.startsWith(path.resolve(rootDir)) || !fs.existsSync(full) || fs.statSync(full).isDirectory()) {
      next();
      return;
    }
    const ext = path.extname(full).toLowerCase();
    const mime =
      ext === '.json'
        ? 'application/json; charset=utf-8'
        : ext === '.csv'
          ? 'text/csv; charset=utf-8'
          : 'application/octet-stream';
    res.setHeader('Content-Type', mime);
    res.end(fs.readFileSync(full));
  };
}

function hextacticsDataPlugin(): Plugin {
  const dataDir = path.resolve(__dirname, 'data');
  const configDir = path.resolve(__dirname, 'config');
  const distDir = path.resolve(__dirname, 'dist');

  return {
    name: 'hextactics-data-plugin',
    configureServer(server) {
      server.middlewares.use(serveStaticDir('/data/', dataDir));
      server.middlewares.use(serveStaticDir('/config/', configDir));
    },
    configurePreviewServer(server) {
      server.middlewares.use(serveStaticDir('/data/', dataDir));
      server.middlewares.use(serveStaticDir('/config/', configDir));
    },
    closeBundle() {
      if (!fs.existsSync(distDir)) return;
      if (fs.existsSync(dataDir)) {
        fs.cpSync(dataDir, path.join(distDir, 'data'), { recursive: true });
      }
      if (fs.existsSync(configDir)) {
        fs.cpSync(configDir, path.join(distDir, 'config'), { recursive: true });
      }
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), hextacticsDataPlugin()],
  base: './',
  server: {
    port: 1420,
    strictPort: true,
  },
  test: {
    environment: 'node',
    globals: true,
  },
});
