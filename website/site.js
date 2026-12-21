const hostname = window.location.hostname.replace(/^www\./, '')
const localHost = hostname === 'localhost' || /^[\d.]+$/.test(hostname) || hostname.includes(':')
const configuredDemoUrl = document.querySelector('meta[name="bokhylle-demo-url"]')?.content.trim()
const demoUrl = configuredDemoUrl || (localHost
  ? `http://${window.location.hostname}:8081`
  : `https://demo.${hostname}`)

for (const link of document.querySelectorAll('.demo-link')) {
  link.href = demoUrl
}

const bookcase = document.querySelector('[data-household-bookcase]')
if (bookcase && 'IntersectionObserver' in window) {
  const observer = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return
    observer.disconnect()
    import('./assets/household-bookcase.js').catch(() => {
      // The ordinary sharing explanation remains available if enhancement fails.
    })
  }, { rootMargin: '300px 0px' })
  observer.observe(bookcase)
}

const tabs = document.querySelector('[data-tabs]')
if (tabs) {
  const buttons = Array.from(tabs.querySelectorAll('button'))
  const views = buttons.map((button) => document.getElementById(button.getAttribute('aria-controls')))
  function select(active) {
    buttons.forEach((button, index) => {
      const selected = index === active
      button.setAttribute('aria-selected', String(selected))
      button.tabIndex = selected ? 0 : -1
      views[index].hidden = !selected
    })
  }

  tabs.setAttribute('role', 'tablist')
  tabs.setAttribute('aria-label', 'App previews')
  buttons.forEach((button, index) => {
    const view = views[index]
    button.id = `tab-${view.id}`
    button.setAttribute('role', 'tab')
    view.setAttribute('role', 'tabpanel')
    view.setAttribute('aria-labelledby', button.id)
    view.tabIndex = 0
    button.addEventListener('click', () => select(index))
    button.addEventListener('keydown', (event) => {
      const next = {
        ArrowRight: (index + 1) % buttons.length,
        ArrowLeft: (index + buttons.length - 1) % buttons.length,
        Home: 0,
        End: buttons.length - 1,
      }[event.key]
      if (next === undefined) return
      event.preventDefault()
      select(next)
      buttons[next].focus()
    })
  })
  select(0)
  tabs.hidden = false
}
