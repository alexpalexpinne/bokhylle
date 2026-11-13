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
if (bookcase) {
  const observer = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return
    observer.disconnect()
    import('./assets/household-bookcase.js').catch(() => {
      // The ordinary sharing explanation remains available if enhancement fails.
    })
  }, { rootMargin: '300px 0px' })
  observer.observe(bookcase)
}
