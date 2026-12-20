import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [sveltekit()],
	// Keep Vite 6 browser exports when the Svelte plugin adds its own condition.
	resolve: { conditions: ['browser', 'module', 'development|production'] },
	build: {
		rollupOptions: {
			treeshake: {
				moduleSideEffects: true
			}
		}
	},
	server: {
		proxy: {
			'/api': 'http://127.0.0.1:8080'
		}
	}
});
