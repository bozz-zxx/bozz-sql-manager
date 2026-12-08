import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { router } from "./router";
import "./styles/app.css";

const theme = localStorage.getItem("sql-manager.theme");
document.documentElement.classList.toggle("light", theme === "light");
document.documentElement.classList.toggle("dark", theme !== "light");

createApp(App).use(createPinia()).use(router).mount("#app");
