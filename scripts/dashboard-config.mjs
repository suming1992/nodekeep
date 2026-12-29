import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const read = name => readFileSync(new URL('../app-rust/b/' + name, import.meta.url), 'utf8')
export const repository = read('repository')
export const version = read('version')
const n = '(0|[1-9][0-9]*)'
if (!/^[A-Za-z0-9][A-Za-z0-9-]*\/[A-Za-z0-9][A-Za-z0-9_.-]*$/.test(repository) ||
    (version !== '0.0.0-local' && !new RegExp('^' + [n,n,n].join('[.]') + '(-beta[.]' + n + ')?$').test(version))) {
  throw new Error('Invalid dashboard repository or version')
}
export function notices(template) {
  return Buffer.from(template.toString('utf8').replace('@REPOSITORY@', repository).replace('@VERSION@', version))
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const fields = { repository, version, notices: notices(read('web/THIRD_PARTY_NOTICES.md')) }
  if (!Object.hasOwn(fields, process.argv[2])) throw new Error('Expected repository, version or notices')
  process.stdout.write(fields[process.argv[2]])
}
