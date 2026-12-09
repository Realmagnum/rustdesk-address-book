<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { useAuthStore } from '../stores/auth'
import {
  changePassword,
  changeUsername,
  getProfile,
  type ProfileInfo
} from '../api/auth'
import { ApiError } from '../api/client'

const auth = useAuthStore()

const profile = ref<ProfileInfo | null>(null)
const loadingProfile = ref(true)

// Password form
const currentPassword = ref('')
const newPassword = ref('')
const confirmPassword = ref('')
const passwordLoading = ref(false)
const passwordError = ref('')
const passwordSuccess = ref('')

// Username form
const usernameCurrentPassword = ref('')
const newUsername = ref('')
const usernameLoading = ref(false)
const usernameError = ref('')
const usernameSuccess = ref('')

async function loadProfile() {
  loadingProfile.value = true

  try {
    profile.value = await getProfile()
  } catch (e: unknown) {
    console.error('Unable to load profile', e)
  } finally {
    loadingProfile.value = false
  }
}

onMounted(loadProfile)

async function handleChangePassword() {
  passwordError.value = ''
  passwordSuccess.value = ''

  if (newPassword.value.length < 12 || newPassword.value.length > 128) {
    passwordError.value = 'Password must contain 12–128 characters'
    return
  }

  if (newPassword.value !== confirmPassword.value) {
    passwordError.value = 'Passwords do not match'
    return
  }

  if (newPassword.value === currentPassword.value) {
    passwordError.value = 'New password must differ from current password'
    return
  }

  passwordLoading.value = true

  try {
    await changePassword(currentPassword.value, newPassword.value)

    passwordSuccess.value = 'Password changed successfully'

    currentPassword.value = ''
    newPassword.value = ''
    confirmPassword.value = ''
  } catch (e: unknown) {
    passwordError.value = e instanceof ApiError
      ? e.message
      : 'Failed to change password'
  } finally {
    passwordLoading.value = false
  }
}

async function handleChangeUsername() {
  usernameError.value = ''
  usernameSuccess.value = ''

  const value = newUsername.value

  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{2,31}$/.test(value)) {
    usernameError.value =
      'Use 3–32 characters: letters, digits, dot, underscore or hyphen. Start with a letter or digit.'
    return
  }

  if (value === profile.value?.username) {
    usernameError.value = 'New username must differ from current username'
    return
  }

  usernameLoading.value = true

  try {
    const result = await changeUsername(
      usernameCurrentPassword.value,
      value
    )

    // Store the newly issued JWT without logging the user out.
    auth.updateToken(result.access_token)
    auth.updateUsername(result.username)

    usernameSuccess.value = 'Username changed successfully'

    usernameCurrentPassword.value = ''
    newUsername.value = ''

    await loadProfile()
  } catch (e: unknown) {
    usernameError.value = e instanceof ApiError
      ? e.message
      : 'Failed to change username'
  } finally {
    usernameLoading.value = false
  }
}
</script>

<template>
  <div class="max-w-3xl mx-auto space-y-6">

    <div>
      <h1 class="text-xl font-semibold text-gray-900 dark:text-rd-text">
        My Profile
      </h1>
      <p class="text-sm text-gray-500 dark:text-rd-text-secondary mt-1">
        Account information and security settings
      </p>
    </div>

    <!-- Account information -->
    <div class="bg-white dark:bg-rd-card border border-gray-200 dark:border-rd-border rounded-xl p-6">

      <h2 class="text-base font-semibold text-gray-900 dark:text-rd-text mb-5">
        Account information
      </h2>

      <div v-if="loadingProfile" class="text-sm text-gray-500">
        Loading profile...
      </div>

      <template v-else-if="profile">
        <div class="flex items-center gap-4">
          <div class="w-14 h-14 rounded-full bg-rd-primary/15 flex items-center justify-center">
            <span class="text-xl font-bold text-rd-primary">
              {{ profile.name?.charAt(0)?.toUpperCase() || 'U' }}
            </span>
          </div>

          <div>
            <h2 class="text-lg font-semibold text-gray-900 dark:text-rd-text">
              {{ profile.name || profile.username }}
            </h2>
            <p class="text-sm text-gray-500 dark:text-rd-text-secondary">
              {{ profile.is_admin ? 'Administrator' : 'User' }}
            </p>
          </div>
        </div>

        <div class="mt-6 pt-5 border-t border-gray-200 dark:border-rd-border space-y-3">

          <div class="flex justify-between text-sm gap-4">
            <span class="text-gray-500 dark:text-rd-text-secondary">Login</span>
            <span class="text-gray-900 dark:text-rd-text font-medium">
              {{ profile.username }}
            </span>
          </div>

          <div class="flex justify-between text-sm gap-4">
            <span class="text-gray-500 dark:text-rd-text-secondary">Email</span>
            <span class="text-gray-900 dark:text-rd-text">
              {{ profile.email || 'Not specified' }}
            </span>
          </div>

          <div class="flex justify-between text-sm gap-4">
            <span class="text-gray-500 dark:text-rd-text-secondary">Role</span>
            <span class="text-gray-900 dark:text-rd-text">
              {{ profile.is_admin ? 'Administrator' : 'User' }}
            </span>
          </div>

        </div>
      </template>
    </div>

    <!-- Change username -->
    <div class="bg-white dark:bg-rd-card border border-gray-200 dark:border-rd-border rounded-xl p-6">

      <h2 class="text-base font-semibold text-gray-900 dark:text-rd-text">
        Change username
      </h2>

      <p class="text-sm text-gray-500 dark:text-rd-text-secondary mt-1 mb-5">
        Change the login used to access your Address Book account.
      </p>

      <form @submit.prevent="handleChangeUsername" class="space-y-4">

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-rd-text-secondary mb-1">
            Current username
          </label>

          <input
            :value="profile?.username || ''"
            disabled
            class="w-full px-3 py-2 text-sm rounded-lg border border-gray-300 dark:border-rd-border bg-gray-100 dark:bg-rd-scaffold text-gray-500 dark:text-rd-text-secondary"
          />
        </div>

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-rd-text-secondary mb-1">
            New username
          </label>

          <input
            v-model="newUsername"
            type="text"
            minlength="3"
            maxlength="32"
            autocomplete="username"
            required
            placeholder="Enter new username"
            class="w-full px-3 py-2 text-sm rounded-lg border border-gray-300 dark:border-rd-border bg-white dark:bg-rd-scaffold text-gray-900 dark:text-rd-text focus:outline-none focus:ring-2 focus:ring-rd-primary"
          />

          <p class="text-xs text-gray-500 dark:text-rd-text-secondary mt-1">
            3–32 characters. Letters, digits, dot, underscore and hyphen.
          </p>
        </div>

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-rd-text-secondary mb-1">
            Current password
          </label>

          <input
            v-model="usernameCurrentPassword"
            type="password"
            autocomplete="current-password"
            required
            class="w-full px-3 py-2 text-sm rounded-lg border border-gray-300 dark:border-rd-border bg-white dark:bg-rd-scaffold text-gray-900 dark:text-rd-text focus:outline-none focus:ring-2 focus:ring-rd-primary"
          />
        </div>

        <div
          v-if="usernameError"
          class="p-3 rounded-lg bg-red-50 dark:bg-red-950/30 text-sm text-red-600 dark:text-red-400"
        >
          {{ usernameError }}
        </div>

        <div
          v-if="usernameSuccess"
          class="p-3 rounded-lg bg-green-50 dark:bg-green-950/30 text-sm text-green-700 dark:text-green-400"
        >
          {{ usernameSuccess }}
        </div>

        <button
          type="submit"
          :disabled="usernameLoading || loadingProfile"
          class="px-5 py-2.5 rounded-lg bg-rd-primary text-white text-sm font-medium hover:opacity-90 disabled:opacity-50 transition-opacity"
        >
          {{ usernameLoading ? 'Saving...' : 'Change username' }}
        </button>

      </form>
    </div>

    <!-- Change password -->
    <div class="bg-white dark:bg-rd-card border border-gray-200 dark:border-rd-border rounded-xl p-6">

      <h2 class="text-base font-semibold text-gray-900 dark:text-rd-text">
        Change password
      </h2>

      <p class="text-sm text-gray-500 dark:text-rd-text-secondary mt-1 mb-5">
        Verify your current password before choosing a new one.
      </p>

      <form @submit.prevent="handleChangePassword" class="space-y-4">

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-rd-text-secondary mb-1">
            Current password
          </label>

          <input
            v-model="currentPassword"
            type="password"
            autocomplete="current-password"
            required
            class="w-full px-3 py-2 text-sm rounded-lg border border-gray-300 dark:border-rd-border bg-white dark:bg-rd-scaffold text-gray-900 dark:text-rd-text focus:outline-none focus:ring-2 focus:ring-rd-primary"
          />
        </div>

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-rd-text-secondary mb-1">
            New password
          </label>

          <input
            v-model="newPassword"
            type="password"
            autocomplete="new-password"
            minlength="12"
            maxlength="128"
            required
            class="w-full px-3 py-2 text-sm rounded-lg border border-gray-300 dark:border-rd-border bg-white dark:bg-rd-scaffold text-gray-900 dark:text-rd-text focus:outline-none focus:ring-2 focus:ring-rd-primary"
          />
        </div>

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-rd-text-secondary mb-1">
            Confirm new password
          </label>

          <input
            v-model="confirmPassword"
            type="password"
            autocomplete="new-password"
            required
            class="w-full px-3 py-2 text-sm rounded-lg border border-gray-300 dark:border-rd-border bg-white dark:bg-rd-scaffold text-gray-900 dark:text-rd-text focus:outline-none focus:ring-2 focus:ring-rd-primary"
          />
        </div>

        <div
          v-if="passwordError"
          class="p-3 rounded-lg bg-red-50 dark:bg-red-950/30 text-sm text-red-600 dark:text-red-400"
        >
          {{ passwordError }}
        </div>

        <div
          v-if="passwordSuccess"
          class="p-3 rounded-lg bg-green-50 dark:bg-green-950/30 text-sm text-green-700 dark:text-green-400"
        >
          {{ passwordSuccess }}
        </div>

        <button
          type="submit"
          :disabled="passwordLoading"
          class="px-5 py-2.5 rounded-lg bg-rd-primary text-white text-sm font-medium hover:opacity-90 disabled:opacity-50 transition-opacity"
        >
          {{ passwordLoading ? 'Saving...' : 'Change password' }}
        </button>

      </form>
    </div>

    <p class="text-xs text-gray-500 dark:text-rd-text-secondary">
      Existing sessions on other devices remain valid until their tokens expire.
      Use the new username the next time you sign in on those devices.
    </p>

  </div>
</template>
