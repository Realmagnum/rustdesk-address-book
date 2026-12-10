import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import * as authApi from '../api/auth'

export const useAuthStore = defineStore('auth', () => {
  const token = ref(localStorage.getItem('token') || '')
  const user = ref<authApi.UserInfo | null>(
    JSON.parse(localStorage.getItem('user') || 'null')
  )

  const isAuthenticated = computed(() => !!token.value)
  const isAdmin = computed(() => user.value?.is_admin ?? false)

  async function login(username: string, password: string) {
    const res = await authApi.login(username, password)
    token.value = res.access_token
    user.value = res.user
    localStorage.setItem('token', res.access_token)
    localStorage.setItem('user', JSON.stringify(res.user))
    await refreshProfile()
  }

  function updateToken(newToken: string) {
    token.value = newToken
    localStorage.setItem('token', newToken)
  }

  async function refreshProfile() {
    if (!token.value) return

    try {
      const profile = await authApi.getProfile()

      if (user.value) {
        user.value = {
          ...user.value,
          username: profile.username,
        }

        localStorage.setItem('user', JSON.stringify(user.value))
      }
    } catch (error) {
      console.warn('Unable to refresh account profile', error)
    }
  }

  function updateUsername(username: string) {
    if (!user.value) return

    user.value = {
      ...user.value,
      username,
    }

    localStorage.setItem('user', JSON.stringify(user.value))
  }

  async function logout() {
    try {
      await authApi.logout()
    } catch {
      // ignore
    }
    token.value = ''
    user.value = null
    localStorage.removeItem('token')
    localStorage.removeItem('user')
  }

  return { token, user, isAuthenticated, isAdmin, login, logout, updateToken, refreshProfile, updateUsername }
})
