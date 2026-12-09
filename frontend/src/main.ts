import { createApp } from "vue";
import { createRouter, createWebHistory } from "vue-router";
import App from "./App.vue";
import ProfilesView from "./views/ProfilesView.vue";
import ProfileView from "./views/ProfileView.vue";
import "./styles.css";

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: "/", name: "profiles", component: ProfilesView },
    {
      path: "/users/:id",
      name: "profile",
      component: ProfileView,
      props: (route) => ({ id: Number(route.params.id) }),
    },
  ],
});

createApp(App).use(router).mount("#app");
