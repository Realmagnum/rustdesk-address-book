import { api } from './client'

export interface LoginResponse {
  access_token: string
  type: string
  user: UserInfo
}

export interface UserInfo {
  username?: string
  name: string
  email: string
  is_admin: boolean
  note: string
}

export function login(username: string, password: string): Promise<LoginResponse> {
  return api('/api/login', {
    method: 'POST',
    body: JSON.stringify({ username, password, id: '', uuid: '' }),
  })
}

export function logout(): Promise<void> {
  return api('/api/logout', { method: 'POST' })
}

export function getCurrentUser(): Promise<UserInfo> {
  return api('/api/currentUser')
}


export function changePassword(
  currentPassword: string,
  newPassword: string
): Promise<{ message: string }> {
  return api('/api/change-password', {
    method: 'POST',
    body: JSON.stringify({
      current_password: currentPassword,
      new_password: newPassword,
    }),
  })
}


export interface ProfileInfo {
  username: string
  name: string
  email: string
  is_admin: boolean
}

export interface ChangeUsernameResponse {
  message: string
  username: string
  access_token: string
  token_type: string
}

export function getProfile(): Promise<ProfileInfo> {
  return api('/api/profile')
}

export function changeUsername(
  currentPassword: string,
  newUsername: string
): Promise<ChangeUsernameResponse> {
  return api('/api/change-username', {
    method: 'POST',
    body: JSON.stringify({
      current_password: currentPassword,
      new_username: newUsername,
    }),
  })
}
