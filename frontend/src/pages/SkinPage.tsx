import { useEffect, useId, useState, type FormEvent } from 'react'
import { ApiError, getPlayerSkin, uploadPlayerSkin, type SkinView } from '../lib/api'
import steveSkin from '../assets/skins/steve.png'
import { playerSkinSrc } from '../lib/playerSkin'
import { useI18n } from '../lib/useI18n'
import SkinFigure from '../components/SkinFigure'
import skinIcon from '../assets/icons/vista-personalization.png'
import PageHero from '../components/PageHero'

export default function SkinPage({ uuid, username, visible }: { uuid: string; username: string; visible: boolean }) {
  const { t } = useI18n()
  const id = useId()
  const [skin, setSkin] = useState<SkinView | null>(null)
  const [loadError, setLoadError] = useState('')
  const [uploadError, setUploadError] = useState('')
  const [selection, setSelection] = useState<{ file: File; url: string } | null>(null)
  const [model, setModel] = useState<'classic' | 'slim'>('classic')
  const [sending, setSending] = useState(false)
  const [version, setVersion] = useState(0)
  useEffect(() => () => { if (selection) URL.revokeObjectURL(selection.url) }, [selection])
  useEffect(() => {
    if (!visible) return
    let active = true
    let pending = false
    const refresh = async () => {
      if (pending || document.visibilityState !== 'visible') return
      pending = true
      try {
        const found = await getPlayerSkin(uuid)
        if (active) { setSkin(found); setLoadError('') }
      } catch { if (active) setLoadError(t('skin.errLoad')) }
      finally { pending = false }
    }
    void refresh()
    const timer = window.setInterval(() => { void refresh() }, 5000)
    return () => { active = false; window.clearInterval(timer) }
  }, [uuid, visible, version, t])
  const busy = sending || ['queued', 'signing', 'ready'].includes(skin?.upload?.status ?? '')
  async function chooseFile(selected: File | undefined) {
    setSelection(null); setUploadError('')
    if (!selected) return
    if (selected.size > 256 * 1024 || !selected.size) { setUploadError(t('skin.errSize')); return }
    try {
      const bytes = new Uint8Array(await selected.slice(0, 24).arrayBuffer())
      const view = new DataView(bytes.buffer)
      if (bytes.length < 24 || ![137,80,78,71,13,10,26,10].every((n, i) => bytes[i] === n) || view.getUint32(16) !== 64 || ![32,64].includes(view.getUint32(20))) {
        setUploadError(t('skin.errDims')); return
      }
      setSelection({ file: selected, url: URL.createObjectURL(selected) })
    } catch { setUploadError(t('skin.errRead')) }
  }
  async function submit(event: FormEvent) {
    event.preventDefault()
    if (!selection || busy) return
    setSending(true); setUploadError('')
    try {
      await uploadPlayerSkin(uuid, selection.file, model)
      setSkin((current) => ({ texture_hash: current?.texture_hash ?? null, model: current?.model ?? 'classic', observed_at: current?.observed_at ?? null, upload: { status: 'queued', error: null } }))
      setVersion((value) => value + 1)
    } catch (error) {
      const status = error instanceof ApiError ? error.status : 0
      setUploadError(status === 400 || status === 413 ? t('skin.err400') : status === 409 ? t('skin.err409') : status === 429 ? t('skin.err429') : status === 404 ? t('skin.err404') : t('skin.errUploadGeneric'))
    } finally { setSending(false) }
  }
  const status = skin?.upload?.status
  return <>
    <PageHero icon={skinIcon} title={t('skin.title')} subtitle={t('skin.subtitle', { username })} />
    {loadError && <div className="note" data-tone="error" role="alert"><p>{loadError}</p><button className="btn" onClick={() => setVersion((value) => value + 1)}>{t('skin.retry')}</button></div>}
    <div className="skin-layout">
      <section className="skin-current" aria-labelledby={`${id}-current`}><h2 id={`${id}-current`}>{t('skin.currentTitle')}</h2>
        <div className="skin-preview-well">{skin !== null ? <SkinFigure src={playerSkinSrc(skin.texture_hash, steveSkin)} fallbackSrc={steveSkin} model={skin.texture_hash ? skin.model : 'classic'} label={skin.texture_hash ? t('skin.currentLabel', { username }) : t('skin.defaultLabel', { username })} /> : <p className="page-sub">{t('skin.loadingCurrent')}</p>}</div>
        <p className="page-sub">{username}<br />{skin?.texture_hash ? (skin.model === 'slim' ? t('skin.modelSlim') : t('skin.modelClassic')) : skin !== null ? t('skin.defaultModel') : t('skin.loading')}</p>
      </section>
      <section className="skin-upload" aria-labelledby={`${id}-upload`}><h2 id={`${id}-upload`}>{t('skin.uploadTitle')}</h2>
        <p className="page-sub">{t('skin.uploadSub')}</p>
        <form onSubmit={submit}>
          <div className="field"><label htmlFor={`${id}-file`}>{t('skin.fileLabel')}</label><input id={`${id}-file`} type="file" accept="image/png,.png" disabled={busy} aria-describedby={`${id}-file-help`} onChange={(event) => { void chooseFile(event.target.files?.[0]) }} /><p className="field-help" id={`${id}-file-help`}>{t('skin.fileHelp')}</p></div>
          <div className="field"><label htmlFor={`${id}-model`}>{t('skin.armModelLabel')}</label><select id={`${id}-model`} value={model} disabled={busy} onChange={(event) => setModel(event.target.value as 'classic' | 'slim')}><option value="classic">{t('skin.armClassic')}</option><option value="slim">{t('skin.armSlim')}</option></select></div>
          {selection && <div className="skin-selected"><SkinFigure key={selection.url} src={selection.url} model={model} label={t('skin.previewAria')} /><div><strong>{t('skin.selectedTitle')}</strong><p className="page-sub">{selection.file.name}</p></div></div>}
          <p className="field-help">{t('skin.mineskinNote')}</p>
          {uploadError && <p className="note" data-tone="error" role="alert">{uploadError}</p>}
          <button className="btn" type="submit" disabled={!selection || busy}>{sending ? t('skin.uploadingBtn') : busy ? t('skin.processingBtn') : t('skin.saveBtn')}</button>
        </form>
        <div role="status" aria-live="polite">
          {(status === 'queued' || status === 'signing') && <p className="note">{t('skin.statusPreparing')}</p>}
          {status === 'ready' && <p className="note">{t('skin.statusReady')}</p>}
          {status === 'saved' && <p className="note" data-tone="success">{t('skin.statusSaved')}</p>}
          {status === 'failed' && <p className="note" data-tone="error">{skin?.upload?.error ?? t('skin.statusFailed')}</p>}
        </div>
      </section>
    </div>
  </>
}
