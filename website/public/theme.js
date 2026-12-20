try {
  const theme = localStorage.getItem('radar-theme')
  if (theme === 'dark' || theme === 'light' || theme === 'system') {
    document.documentElement.dataset.theme = theme
  }
} catch {
  // Native color-scheme negotiation also works when storage is blocked.
}
