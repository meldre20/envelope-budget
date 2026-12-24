import { readFileSync, writeFileSync, readdirSync } from 'node:fs'

const files = readdirSync('dist/assets')
const asset = ext => readFileSync('dist/assets/' + files.find(file => file.endsWith(ext)), 'utf8')
const html = readFileSync('index.html', 'utf8')
  .replace('</head>', () => '<style>' + asset('.css') + '</style></head>')
  .replace(/<script.*?<\/script>/, () => '<script type="module">' + asset('.js').replaceAll('</script', '<\\/script') + '</script>')
writeFileSync('dist/preview.html', html)
