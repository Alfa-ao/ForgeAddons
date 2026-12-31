import { createApp } from 'vue';
import { createPinia } from 'pinia';
import App from './App.vue';
import { logError } from './api/system';
import './styles/tokens.css';
import './styles/frame.css';
import './styles/overlays.css';
import './styles/select.css';
import './styles/catalog.css';
import './styles/cards.css';
import './styles/drawer.css';
import './styles/settings.css';
import './styles/tasks.css';
import './styles/system.css';
import './styles/gtip.css';
import './styles/boot.css';

const app = createApp(App);
app.config.errorHandler = (error, _instance, info) => {
    logError('ui', `${info}: ${String(error)}`);
};
window.addEventListener('unhandledrejection', (event) => {
    logError('ui', `promise: ${String(event.reason)}`);
});
app.use(createPinia()).mount('#app');