import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type ReactNode,
} from 'react'
import {
  ApiError,
  addConversationMembers,
  createChatConversation,
  getChatConversations,
  getChatMessages,
  getConversationMessages,
  leaveConversation,
  markConversationRead,
  searchChatUsers,
  sendChatMessage,
  sendConversationMessage,
  type ChatConversation,
  type ChatMessage,
  type ChatParticipant,
  type ChatUserSearchResult,
} from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { displayPlayerName } from '../lib/playerName'
import { playSound } from '../lib/sounds'
import messengerIcon from '../assets/icons/vista-messenger.png'
import globeIcon from '../assets/icons/vista-search-globe.png'

interface Props {
  visible: boolean
  onOpenAccount?: () => void
  initialConversation?: { id: string; activation: number } | null
  onOpenProfile?: (identifier: string) => void
}

type Selection = 'realm' | string
type ComposerState = { kind: 'dm' | 'group'; conversationId?: string }

function formatTime(isoString: string): string {
  try {
    const date = new Date(isoString)
    return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  } catch {
    return ''
  }
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean)
  const value = parts.slice(0, 2).map((part) => part[0]).join('')
  return value.toUpperCase() || '?'
}

function dmPartner(conversation: ChatConversation, selfId?: number): ChatParticipant | null {
  return (
    conversation.participants.find((participant) => participant.user_id !== selfId) ??
    conversation.participants[0] ??
    null
  )
}

function ChatAvatar({ name, size = 28 }: { name: string; size?: number }) {
  return (
    <span
      className="aero-avatar-chip"
      aria-hidden="true"
      style={{
        width: size,
        height: size,
        fontSize: Math.max(10, Math.round(size * 0.38)),
      }}
    >
      {initials(name)}
    </span>
  )
}

function conversationPreview(conversation: ChatConversation): string {
  if (!conversation.last_message) return 'No messages yet'
  return `${displayPlayerName(conversation.last_message.sender_name)}: ${conversation.last_message.text}`
}

function composerMessage(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.status === 404) return 'That conversation is no longer available.'
    if (error.status === 409) return 'This group is already full.'
    if (error.status === 400) return 'Check the name and the selected accounts.'
    if (error.status === 429) return 'Too many attempts. Wait a moment and try again.'
  }
  return 'Could not start the conversation. Please try again.'
}

/** One live thread: the realm bridge (selection === 'realm') or one conversation. */
function ChatThread({
  selection,
  conversation,
  visible,
  userId,
  senderName,
  onRefreshList,
  onUnavailable,
  onOpenAccount,
  onOpenProfile,
}: {
  selection: Selection
  conversation: ChatConversation | null
  visible: boolean
  userId: number | null
  senderName: string
  onRefreshList: () => void
  onUnavailable: () => void
  onOpenAccount?: () => void
  onOpenProfile?: (identifier: string) => void
}) {
  const isRealm = selection === 'realm'
  const [messages, setMessages] = useState<ChatMessage[]>([])
  const [text, setText] = useState('')
  const [sending, setSending] = useState(false)
  const [error, setError] = useState('')
  const [loading, setLoading] = useState(true)

  const messagesEndRef = useRef<HTMLDivElement>(null)
  const isScrolledToBottomRef = useRef(true)
  const containerRef = useRef<HTMLDivElement>(null)
  const lastIdRef = useRef(0)

  const scrollToBottom = (behavior: ScrollBehavior = 'smooth') => {
    messagesEndRef.current?.scrollIntoView({ behavior })
  }

  const handleScroll = () => {
    if (!containerRef.current) return
    const { scrollTop, scrollHeight, clientHeight } = containerRef.current
    isScrolledToBottomRef.current = scrollHeight - scrollTop - clientHeight < 50
  }

  useEffect(() => {
    if (!visible) return
    let active = true

    const fetchLatest = async () => {
      try {
        const sinceId = lastIdRef.current > 0 ? lastIdRef.current : undefined
        const fetched = isRealm
          ? await getChatMessages(sinceId, 50)
          : await getConversationMessages(selection, sinceId, 50)
        if (!active) return

        if (fetched.length > 0) {
          setMessages((prev) => {
            const existingIds = new Set(prev.map((message) => message.id))
            const newOnes = fetched.filter((message) => !existingIds.has(message.id))
            if (newOnes.length === 0) return prev
            const combined = [...prev, ...newOnes]
            lastIdRef.current = combined[combined.length - 1].id
            return combined
          })
          if (isScrolledToBottomRef.current) {
            setTimeout(() => scrollToBottom(), 50)
          }
          if (!isRealm && userId !== null && document.visibilityState === 'visible') {
            try {
              await markConversationRead(selection, fetched[fetched.length - 1].id)
              onRefreshList()
            } catch {
              // A failed read receipt must not break the conversation.
            }
          }
        }
        setError('')
      } catch (caught) {
        if (!active) return
        if (caught instanceof ApiError && caught.status === 404 && !isRealm) {
          onUnavailable()
          setError('That conversation is no longer available.')
        } else {
          setError('Chat connection paused. Retrying…')
        }
      } finally {
        if (active) setLoading(false)
      }
    }

    void fetchLatest()
    const interval = window.setInterval(() => {
      if (document.visibilityState === 'visible') {
        void fetchLatest()
      }
    }, 1500)

    return () => {
      active = false
      window.clearInterval(interval)
    }
  }, [isRealm, selection, visible, userId, onRefreshList, onUnavailable])

  const handleSend = async (event: FormEvent) => {
    event.preventDefault()
    const trimmed = text.trim()
    if (!trimmed || sending || userId === null) return

    setSending(true)
    setError('')
    try {
      playSound('click')
      const sent = isRealm
        ? await sendChatMessage(trimmed)
        : await sendConversationMessage(selection, trimmed)
      playSound('done')
      setText('')
      setMessages((prev) => {
        if (prev.some((message) => message.id === sent.id)) return prev
        lastIdRef.current = sent.id
        return [...prev, sent]
      })
      if (!isRealm) {
        try {
          await markConversationRead(selection, sent.id)
        } catch {
          // Unread state repairs on the next list refresh.
        }
        onRefreshList()
      }
      setTimeout(() => scrollToBottom('smooth'), 50)
    } catch (caught) {
      if (caught instanceof ApiError && caught.status === 403) {
        setError('Your account is currently muted or banned from sending chat messages.')
      } else {
        setError('Could not send message. Please try again.')
      }
    } finally {
      setSending(false)
    }
  }

  const title = conversation?.title ?? 'Minecraft Realm'
  const placeholder = isRealm
    ? 'Type a message to the Minecraft realm… (Enter)'
    : conversation?.kind === 'group'
      ? `Message ${title}…`
      : `Message ${title} privately…`

  return (
    <>
      {error && (
        <div className="note" data-tone="error" role="alert" style={{ margin: '10px 12px 0' }}>
          <p>{error}</p>
        </div>
      )}

      <div ref={containerRef} onScroll={handleScroll} className="chat-messages-pane">
        {loading && messages.length === 0 ? (
          <p className="loading" style={{ margin: 'auto' }}>
            {isRealm ? 'Loading server messages…' : 'Loading conversation…'}
          </p>
        ) : messages.length === 0 ? (
          <div style={{ margin: 'auto', textAlign: 'center', padding: 20 }}>
            <p className="row-name" style={{ fontSize: 14 }}>
              {isRealm ? 'No chat messages yet.' : 'No messages in this conversation yet.'}
            </p>
            <p className="muted" style={{ fontSize: 12, marginTop: 4 }}>
              {isRealm
                ? 'Send a message below to broadcast to all players currently on the Minecraft server.'
                : conversation?.kind === 'group'
                  ? 'Start the conversation for everyone in this group.'
                  : 'Say hello — this chat stays between the two of you.'}
            </p>
          </div>
        ) : (
          messages.map((message) => {
            const isGame = message.source === 'game'
            const isMine =
              !isGame &&
              userId !== null &&
              displayPlayerName(message.sender_name).toLowerCase() === displayPlayerName(senderName).toLowerCase()
            return (
              <div key={message.id} className="chat-bubble-row" data-mine={isMine ? 'true' : undefined}>
                <ChatAvatar name={displayPlayerName(message.sender_name)} size={28} />

                <div className="chat-bubble">
                  <div className="chat-bubble-meta">
                    {onOpenProfile ? (
                      <button
                        type="button"
                        className="chat-bubble-author"
                        onClick={() => onOpenProfile(message.sender_name)}
                        style={{
                          background: 'none',
                          border: 0,
                          padding: 0,
                          cursor: 'pointer',
                          textDecoration: 'underline',
                        }}
                        title={`View ${displayPlayerName(message.sender_name)}'s profile`}
                      >
                        {displayPlayerName(message.sender_name)}
                      </button>
                    ) : (
                      <span className="chat-bubble-author">{displayPlayerName(message.sender_name)}</span>
                    )}
                    <span className="aero-badge" data-tone={isGame ? 'ok' : 'info'}>
                      {isGame ? 'Minecraft' : isRealm ? 'Web' : 'Private'}
                    </span>
                    <span className="chat-bubble-time">{formatTime(message.created_at)}</span>
                  </div>
                  <div className="chat-bubble-text">{message.text}</div>
                </div>
              </div>
            )
          })
        )}
        <div ref={messagesEndRef} />
      </div>

      {userId !== null ? (
        <form onSubmit={handleSend} className="chat-composer" style={{ flexDirection: 'column', alignItems: 'stretch', gap: 6 }}>
          <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
            <input
              type="text"
              placeholder={placeholder}
              aria-label={placeholder}
              value={text}
              maxLength={256}
              onChange={(event) => setText(event.target.value)}
              disabled={sending}
            />
            <button type="submit" disabled={sending || !text.trim()} className="btn btn-primary" style={{ minWidth: 96 }}>
              {sending ? 'Sending…' : 'Send'}
            </button>
          </div>

          <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11 }} className="muted">
            <span>
              {isRealm ? 'Broadcasting in-game as ' : 'Sending privately as '}
              <strong>{senderName}</strong>
            </span>
            <span>{text.length} / 256</span>
          </div>
        </form>
      ) : (
        <div className="chat-composer" style={{ justifyContent: 'space-between' }}>
          <span className="muted" style={{ fontSize: 12 }}>
            Log in to your account to send messages, direct messages and group chat.
          </span>
          {onOpenAccount && (
            <button type="button" className="btn btn-primary btn-sm" onClick={onOpenAccount}>
              Log In
            </button>
          )}
        </div>
      )}
    </>
  )
}

export default function ChatPage({ visible, onOpenAccount, initialConversation = null, onOpenProfile }: Props) {
  const { user } = useAuth()
  const [selection, setSelection] = useState<Selection>(initialConversation?.id ?? 'realm')
  const [seenConversationActivation, setSeenConversationActivation] = useState(initialConversation?.activation ?? 0)
  const [conversations, setConversations] = useState<ChatConversation[]>([])
  const [refreshTick, setRefreshTick] = useState(0)
  if (initialConversation && initialConversation.activation !== seenConversationActivation) {
    setSeenConversationActivation(initialConversation.activation)
    setSelection(initialConversation.id)
    setRefreshTick((value) => value + 1)
  }
  const [sidebarError, setSidebarError] = useState('')

  const [composer, setComposer] = useState<ComposerState | null>(null)
  const [composerQuery, setComposerQuery] = useState('')
  const [composerResults, setComposerResults] = useState<ChatUserSearchResult[]>([])
  const [composerSelected, setComposerSelected] = useState<ChatUserSearchResult[]>([])
  const [groupName, setGroupName] = useState('')
  const [composerBusy, setComposerBusy] = useState(false)
  const [composerError, setComposerError] = useState('')

  const activeSelection: Selection = user ? selection : 'realm'
  const isRealm = activeSelection === 'realm'
  const activeConversation = isRealm
    ? null
    : conversations.find((conversation) => conversation.id === activeSelection) ?? null
  const directMessages = conversations.filter((conversation) => conversation.kind === 'dm')
  const groupChats = conversations.filter((conversation) => conversation.kind === 'group')

  const refreshList = useCallback(() => {
    setRefreshTick((value) => value + 1)
  }, [])

  const handleUnavailable = useCallback(() => {
    setSelection('realm')
    setRefreshTick((value) => value + 1)
  }, [])

  useEffect(() => {
    if (!visible || !user) return
    let active = true

    const load = async () => {
      try {
        const list = await getChatConversations()
        if (active) setConversations(list)
      } catch {
        // Keep the previous snapshot; the next poll retries.
      }
    }

    void load()
    const interval = window.setInterval(() => {
      if (document.visibilityState === 'visible') {
        void load()
      }
    }, 5000)

    return () => {
      active = false
      window.clearInterval(interval)
    }
  }, [visible, user, refreshTick])

  useEffect(() => {
    if (!composer) return
    const term = composerQuery.trim()
    if (term.length < 2) return
    let active = true
    const timer = window.setTimeout(async () => {
      try {
        const results = await searchChatUsers(term)
        if (active) setComposerResults(results)
      } catch {
        if (active) setComposerResults([])
      }
    }, 250)

    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [composer, composerQuery])

  useEffect(() => {
    if (!composer) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !composerBusy) {
        setComposer(null)
        setComposerError('')
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [composer, composerBusy])

  const openComposer = (kind: 'dm' | 'group', conversationId?: string) => {
    playSound('open')
    setComposer({ kind, conversationId })
    setComposerQuery('')
    setComposerResults([])
    setComposerSelected([])
    setGroupName('')
    setComposerError('')
  }

  const closeComposer = () => {
    if (composerBusy) return
    setComposer(null)
    setComposerError('')
  }

  const startDirectMessage = async (candidate: ChatUserSearchResult) => {
    if (!composer || composerBusy) return
    setComposerBusy(true)
    setComposerError('')
    try {
      const conversation = await createChatConversation('dm', null, [candidate.user_id])
      playSound('done')
      setComposer(null)
      setConversations((previous) => [
        conversation,
        ...previous.filter((item) => item.id !== conversation.id),
      ])
      setSelection(conversation.id)
      refreshList()
    } catch (caught) {
      setComposerError(composerMessage(caught))
    } finally {
      setComposerBusy(false)
    }
  }

  const pickComposerUser = (candidate: ChatUserSearchResult) => {
    if (!composer) return
    if (composer.kind === 'dm' && !composer.conversationId) {
      void startDirectMessage(candidate)
      return
    }
    const alreadySelected = composerSelected.some((selected) => selected.user_id === candidate.user_id)
    if (!alreadySelected && composerSelected.length >= 19) {
      setComposerError('A group can hold up to 20 members.')
      return
    }
    setComposerError('')
    setComposerSelected((previous) =>
      previous.some((selected) => selected.user_id === candidate.user_id)
        ? previous.filter((selected) => selected.user_id !== candidate.user_id)
        : [...previous, candidate],
    )
  }

  const submitComposer = async (event: FormEvent) => {
    event.preventDefault()
    if (!composer || composerBusy) return
    if (composer.kind === 'dm' && !composer.conversationId) return
    if (composerSelected.length === 0) {
      setComposerError('Pick at least one account.')
      return
    }
    const name = groupName.trim()
    if (!composer.conversationId && name.length === 0) {
      setComposerError('Give the group a name.')
      return
    }

    setComposerBusy(true)
    setComposerError('')
    try {
      const userIds = composerSelected.map((selected) => selected.user_id)
      if (composer.conversationId) {
        const updated = await addConversationMembers(composer.conversationId, userIds)
        setConversations((previous) =>
          previous.map((item) => (item.id === updated.id ? updated : item)),
        )
        playSound('done')
        setComposer(null)
      } else {
        const conversation = await createChatConversation('group', name, userIds)
        playSound('done')
        setComposer(null)
        setConversations((previous) => [
          conversation,
          ...previous.filter((item) => item.id !== conversation.id),
        ])
        setSelection(conversation.id)
      }
      refreshList()
    } catch (caught) {
      setComposerError(composerMessage(caught))
    } finally {
      setComposerBusy(false)
    }
  }

  const leaveGroup = async () => {
    if (!activeConversation) return
    if (!window.confirm(`Leave "${activeConversation.title}"? The conversation stays for its other members.`)) {
      return
    }
    setSidebarError('')
    try {
      await leaveConversation(activeConversation.id)
      playSound('close')
      setSelection('realm')
      refreshList()
    } catch {
      setSidebarError('Could not leave the conversation. Please try again.')
    }
  }

  const composerTitle = composer?.conversationId
    ? `Add members to ${activeConversation?.title ?? 'group'}`
    : composer?.kind === 'group'
      ? 'New group chat'
      : 'New direct message'

  const composerResultsVisible = composer?.conversationId
    ? composerResults.filter(
        (candidate) =>
          !activeConversation?.participants.some(
            (participant) => participant.user_id === candidate.user_id,
          ),
      )
    : composerResults

  return (
    <div className="chat-workspace-shell">
      <div className="chat-head-bar">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
          <img src={messengerIcon} alt="" style={{ width: 32, height: 32, flexShrink: 0 }} />
          <div style={{ minWidth: 0 }}>
            <h1>{activeConversation ? activeConversation.title : 'Minecraft Realm Chat'}</h1>
            <p className="chat-thread-sub">
              {isRealm
                ? 'Live server bridge. Messages broadcast directly to players in-game.'
                : activeConversation?.kind === 'group'
                  ? `${activeConversation.participants.length} members · private, website only`
                  : 'Direct message · private, website only'}
            </p>
          </div>
        </div>

        <div className="btn-row" style={{ gap: 8 }}>
          {activeConversation?.kind === 'group' && (
            <>
              <button
                type="button"
                className="btn btn-quiet btn-sm"
                onClick={() => openComposer('group', activeConversation.id)}
              >
                Add members
              </button>
              <button type="button" className="btn btn-quiet btn-sm" onClick={() => void leaveGroup()}>
                Leave
              </button>
            </>
          )}
          <span className="aero-badge" data-tone={isRealm ? 'ok' : 'info'}>
            {isRealm ? 'Live Bridge' : 'Private'}
          </span>
        </div>
      </div>

      {sidebarError && (
        <div className="note" data-tone="error" role="alert" style={{ margin: 0 }}>
          <p>{sidebarError}</p>
        </div>
      )}

      <div className="chat-body">
        <aside className="chat-sidebar">
          <div style={{ display: 'flex', gap: 6 }}>
            <button
              type="button"
              className="btn btn-quiet btn-sm"
              style={{ flex: 1 }}
              onClick={() => openComposer('dm')}
              disabled={!user}
            >
              + Direct
            </button>
            <button
              type="button"
              className="btn btn-quiet btn-sm"
              style={{ flex: 1 }}
              onClick={() => openComposer('group')}
              disabled={!user}
            >
              + Group
            </button>
          </div>

          <div className="chat-sidebar-scroll">
            <button
              type="button"
              className="chat-conv-btn"
              data-active={isRealm ? 'true' : undefined}
              onClick={() => setSelection('realm')}
              aria-current={isRealm ? 'page' : undefined}
            >
              <img src={globeIcon} alt="" style={{ width: 26, height: 26, flexShrink: 0 }} />
              <span className="chat-conv-meta">
                <span className="chat-conv-title" style={{ display: 'block' }}>Minecraft Realm</span>
                <span className="chat-conv-preview" style={{ display: 'block' }}>Global · bridged in-game</span>
              </span>
            </button>

            {user && directMessages.length > 0 && (
              <p className="muted" style={{ margin: '6px 4px 0', fontSize: 10, fontWeight: 700, textTransform: 'uppercase' }}>
                Direct messages
              </p>
            )}
            {user &&
              directMessages.map((conversation) => {
                const partner = dmPartner(conversation, user.id)
                return (
                  <ConversationButton
                    key={conversation.id}
                    active={activeSelection === conversation.id}
                    title={conversation.title}
                    preview={conversationPreview(conversation)}
                    unread={conversation.unread_count}
                    avatar={<ChatAvatar name={partner?.name ?? conversation.title} size={26} />}
                    onClick={() => setSelection(conversation.id)}
                  />
                )
              })}

            {user && groupChats.length > 0 && (
              <p className="muted" style={{ margin: '6px 4px 0', fontSize: 10, fontWeight: 700, textTransform: 'uppercase' }}>
                Groups
              </p>
            )}
            {user &&
              groupChats.map((conversation) => (
                <ConversationButton
                  key={conversation.id}
                  active={activeSelection === conversation.id}
                  title={conversation.title}
                  preview={conversationPreview(conversation)}
                  unread={conversation.unread_count}
                  avatar={<ChatAvatar name={conversation.title} size={26} />}
                  onClick={() => setSelection(conversation.id)}
                />
              ))}

            {user && conversations.length === 0 && (
              <p className="muted" style={{ margin: '10px 4px', fontSize: 11, lineHeight: 1.5 }}>
                No direct messages or groups yet. Start one with the buttons above.
              </p>
            )}

            {!user && (
              <p className="muted" style={{ margin: '10px 4px', fontSize: 11, lineHeight: 1.5 }}>
                Log in to use direct messages and group chat.
              </p>
            )}
          </div>
        </aside>

        <div className="chat-thread">
          <ChatThread
            key={activeSelection}
            selection={activeSelection}
            conversation={activeConversation}
            visible={visible}
            userId={user?.id ?? null}
            senderName={user?.displayed_nickname ?? user?.login_displayed ?? 'your account'}
            onRefreshList={refreshList}
            onUnavailable={handleUnavailable}
            onOpenAccount={onOpenAccount}
            onOpenProfile={onOpenProfile}
          />
        </div>
      </div>

      {composer && (
        <div
          className="aero-modal-backdrop"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) closeComposer()
          }}
        >
          <div className="aero-modal" role="dialog" aria-modal="true" aria-label={composerTitle}>
            <div className="aero-modal-head">
              <h2>{composerTitle}</h2>
              <button type="button" className="btn btn-quiet btn-sm" onClick={closeComposer} disabled={composerBusy}>
                Close
              </button>
            </div>

            <form onSubmit={submitComposer} className="form" style={{ gap: 12 }}>
              {composer.kind === 'group' && !composer.conversationId && (
                <div className="field">
                  <label htmlFor="chat-group-name">Group name</label>
                  <input
                    id="chat-group-name"
                    type="text"
                    value={groupName}
                    maxLength={48}
                    onChange={(event) => setGroupName(event.target.value)}
                    placeholder="Weekend explorers"
                  />
                </div>
              )}

              <div className="field">
                <label htmlFor="chat-find-users">Find accounts</label>
                <input
                  id="chat-find-users"
                  type="search"
                  value={composerQuery}
                  onChange={(event) => {
                    setComposerQuery(event.target.value)
                    if (event.target.value.trim().length < 2) setComposerResults([])
                  }}
                  placeholder="Type a login, name or Minecraft username…"
                  autoFocus
                />
              </div>

              {composerSelected.length > 0 && (
                <div className="chat-member-chip-list">
                  {composerSelected.map((selected) => (
                    <span key={selected.user_id} className="chat-member-chip">
                      <span>{selected.name}</span>
                      <button
                        type="button"
                        onClick={() => pickComposerUser(selected)}
                        title={`Remove ${selected.name}`}
                        aria-label={`Remove ${selected.name}`}
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
              )}

              <div className="chat-search-results">
                {composerResultsVisible.length === 0 ? (
                  <p className="muted" style={{ margin: 10, fontSize: 12 }}>
                    {composerQuery.trim().length < 2
                      ? 'Type at least two characters to search.'
                      : 'No matching accounts.'}
                  </p>
                ) : (
                  composerResultsVisible.map((candidate) => {
                    const isSelected = composerSelected.some((selected) => selected.user_id === candidate.user_id)
                    return (
                      <button
                        key={candidate.user_id}
                        type="button"
                        className="chat-search-result-btn"
                        onClick={() => pickComposerUser(candidate)}
                        disabled={composerBusy}
                        aria-pressed={composer.kind === 'dm' ? undefined : isSelected}
                      >
                        <ChatAvatar name={candidate.name} size={26} />
                        <span style={{ minWidth: 0, flex: 1 }}>
                          <span style={{ display: 'block', fontSize: 12, fontWeight: 700 }}>{candidate.name}</span>
                          <span className="muted" style={{ display: 'block', fontSize: 10 }}>
                            {candidate.uuid ? 'Linked Minecraft account' : 'Website account'}
                          </span>
                        </span>
                        {isSelected && <span className="aero-badge" data-tone="info">Selected</span>}
                      </button>
                    )
                  })
                )}
              </div>

              {composerError && (
                <p className="field-error" role="alert">{composerError}</p>
              )}

              {composer.kind !== 'dm' && (
                <button
                  type="submit"
                  className="btn btn-primary"
                  disabled={
                    composerBusy ||
                    composerSelected.length === 0 ||
                    (!composer.conversationId && groupName.trim().length === 0)
                  }
                >
                  {composerBusy
                    ? 'Working…'
                    : composer.conversationId
                      ? 'Add members'
                      : 'Create group'}
                </button>
              )}
            </form>
          </div>
        </div>
      )}
    </div>
  )
}

function ConversationButton({
  active,
  title,
  preview,
  unread,
  avatar,
  onClick,
}: {
  active: boolean
  title: string
  preview: string
  unread: number
  avatar: ReactNode
  onClick: () => void
}) {
  return (
    <button
      type="button"
      className="chat-conv-btn"
      data-active={active ? 'true' : undefined}
      onClick={onClick}
      aria-current={active ? 'page' : undefined}
    >
      {avatar}
      <span className="chat-conv-meta">
        <span className="chat-conv-title" style={{ display: 'block' }}>{title}</span>
        <span className="chat-conv-preview" style={{ display: 'block' }}>{preview}</span>
      </span>
      {unread > 0 && (
        <span className="chat-unread-badge" aria-label={`${unread} unread`}>
          {unread > 99 ? '99+' : unread}
        </span>
      )}
    </button>
  )
}
