import { defineConfig, transformWithEsbuild, type Plugin } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { viteSingleFile } from 'vite-plugin-singlefile';

/**
 * Minifies generated Tailwind utility CSS while keeping design tokens (`data-theme="..."`)
 * and `contract.css` selectors verbatim so `scripts/verify-contract.mjs` stays 100% intact.
 */
function selectiveCssMinifyPlugin(): Plugin {
  return {
    name: 'dtsync-selective-css-minify',
    apply: 'build',
    enforce: 'post',
    async transformIndexHtml(html) {
      const styleMatch = /(<style[^>]*>)([\s\S]*?)(<\/style>)/i.exec(html);
      if (!styleMatch) return html;
      const [fullMatch, openTag, cssBody, closeTag] = styleMatch;
      const tokensIdx = cssBody.indexOf('/*! @dtsync-tokens-start */');
      const contractIdx = cssBody.indexOf('/*! @dtsync-contract-start */');
      if (tokensIdx === -1 || contractIdx === -1 || contractIdx <= tokensIdx) {
        return html;
      }
      const tailwindPart = cssBody.slice(0, tokensIdx);
      const tokensAndContractPart = cssBody.slice(tokensIdx);
      const minified = await transformWithEsbuild(tailwindPart, 'tailwind.css', {
        loader: 'css',
        minify: true,
      });
      const rebuilt = `${openTag}${minified.code}${tokensAndContractPart}${closeTag}`;
      return html.replace(fullMatch, () => rebuilt);
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), viteSingleFile(), selectiveCssMinifyPlugin()],
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    cssCodeSplit: false,
    assetsInlineLimit: 100_000_000,
    minify: true,
    cssMinify: false,
  },
});
