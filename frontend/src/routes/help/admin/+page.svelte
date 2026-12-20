<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { base } from '$app/paths';

	onMount(() => {
		goto(`${base}/admin/`, { replaceState: true });
	});
</script>

<main class="container">
	<p>Redirecting to <a href={`${base}/admin/`}>Admin Console</a>…</p>
</main>
