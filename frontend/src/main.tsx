import { createRoot } from 'react-dom/client'
import { App } from './App'
import { AuthProvider } from './auth/AuthContext'
import './index.css'

// No StrictMode: it runs effects twice in dev, so the first view-my-tasks shown would already be a cache hit.
createRoot(document.getElementById('root')!).render(
  <AuthProvider>
    <App />
  </AuthProvider>,
)
