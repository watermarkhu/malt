import DefaultTheme from 'vitepress/theme'
import Layout from './Layout.vue'
import HomePage from './components/HomePage.vue'
import Playground from './components/Playground.vue'
import './styles/tokens.css'
import './styles/ui.css'
import './styles/docs.css'
import './styles/home.css'

export default {
  extends: DefaultTheme,
  Layout,
  enhanceApp({ app }) {
    app.component('HomePage', HomePage)
    app.component('Playground', Playground)
  },
}
