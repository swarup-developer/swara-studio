import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	preprocess: vitePreprocess(),
	kit: {
		// SvelteKit hashes the generated bootstrap script in static HTML.
		csp: {
			mode: 'hash',
			directives: {
				'script-src': ['self', 'https://accounts.google.com'],
				'object-src': ['none'],
				'base-uri': ['self'],
				'form-action': ['self']
			}
		},
		paths: {
			base: process.env.BASE_PATH ?? ''
		},
		prerender: {
			handleMissingId: 'ignore'
		},
		adapter: adapter({
			pages: 'build',
			assets: 'build',
			fallback: '200.html'
		})
	}
};

export default config;
