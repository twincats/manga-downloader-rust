import { invoke } from '@tauri-apps/api/core'

export function safeWindowsDirectoryName(input: string, maxLen = 120): string {
  const reserved = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i
  const rep = '_' // Gantilah dengan karakter pengganti yang sesuai jika perlu

  let s = (input ?? '').normalize('NFKC')

  // Remove control characters and normalize whitespace
  s = s
    .replace(/[\u0000-\u001F\u007F]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()

  // Replace Windows illegal characters (\/:*?"<>|)
  s = s.replace(/[\/\\:*?"<>|]/g, rep)

  // Remove leading/trailing spaces and dots
  s = s.replace(/^[.\s]+/, '').replace(/[.\s]+$/, '')

  // Collapse multiple occurrences of the separator
  s = s.replace(/_+/g, rep)

  // Handle empty name and reserved Windows names
  if (!s) s = 'untitled'
  if (reserved.test(s)) s = `${s}${rep}dir`

  // Ensure length limit
  if (s.length > maxLen) s = s.slice(0, maxLen).replace(/[.\s-]+$/, '')

  return s
}

export interface Config {
  key: string
  value: string
}

export async function getConfig(key: string): Promise<string> {
  const config: Config = (await invoke('rpc', {
    action: 'config.get',
    payload: { key: key },
  })) as Config
  return config.value
}

export async function getDownloadDir(
  title: string = 'untitled',
  chapter: string | number = '000'
): Promise<string> {
  const downloadDir = await getConfig('download_dir')
  return `${downloadDir}/${safeWindowsDirectoryName(title)}/${chapter}`
}
