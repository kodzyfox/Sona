import { mount } from 'svelte';
import '@fontsource-variable/inter';
import './style.css';
import App from './App.svelte';
import Overlay from './Overlay.svelte';

const overlay = location.hash === '#overlay';
document.documentElement.classList.toggle('overlay', overlay);
mount(overlay ? Overlay : App, { target: document.getElementById('app')! });
