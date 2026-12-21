// Installation-wide screens for the offline workspace study. No command, upload or sign-in runs here.
const pvInstallationTitles = {
  workspace: 'Provost',
  'new-product': 'New Product',
  'install-discover': 'Start with an idea',
  'install-import': 'Bring in a Product',
  'install-plan': 'Plan a Product',
  'install-plan-spec': 'From a specification',
  'install-plan-repo': 'From a repository',
  'install-restore': 'Restore a Product',
  uploads: 'Uploads',
  'install-intake': 'Awaiting a Product',
  'install-review': 'Search walkthrough',
  'install-retry': 'Field notes',
  'install-agent-runs': 'Agent Runs',
  'install-run': 'Prepare a Product',
  profiles: 'Agent profiles',
  'install-profile': 'Writing',
  'install-profile-add': 'Add profile',
  'install-profile-run': 'Profile history',
  'install-default': 'System default',
  machines: 'Machines',
  'install-machine-add': 'Add a machine',
  'install-local': 'This machine',
  'install-studio': 'Studio',
  'install-local-limits': 'Local limits',
  'install-studio-limits': 'Studio limits',
  'install-line': 'Move a line',
  tokens: 'Tokens',
  'install-token': 'Proofreader',
  'install-token-add': 'Make a token',
  'install-setup': 'Setup links',
  'emergency-stop': 'Shutdown'
}

function pvInstallationTitle(page) {
  return Object.hasOwn(pvInstallationTitles, page) ? pvInstallationTitles[page] : ''
}

function pvInstallation(ui) {
  const {page, nav, group, label, heading, note, fact, pair, act, state, field, form, safe} = ui
  const title = pvInstallationTitle(page)
  if (!title) return ''
  const value = (id, fallback) => safe(String(state[id] || '').trim() || fallback)
  const profile = state.profileSaved ? value('profileName', 'Writing') : 'Writing'
  const command = state.profileSaved ? value('profileCommand', 'claude --model sonnet') : 'claude --model sonnet'
  const selected = state.profileDefault && !state.configuredDefault
  const agent = selected ? profile : 'Codex'
  const system = () => nav('install-default', 'System default', 'lamp', '', agent)
  const review = (id, name, description, result) => act(id, name, description, 'Simulate', result)
  const draft = (id, name, result, required) => form(id, name, 'Save draft', result, required)
  const local = Boolean(state.lineMoved || state.studioEnded)
  const mainLine = 'Folio · Main'
  switch (page) {
    case 'workspace':
      return heading(title) +
        group(nav('all-needs', 'Needs you', 'info') + nav('new-product', 'New Product', 'add') + nav('uploads', 'Uploads', 'upload')) +
        group(nav('install-agent-runs', 'Agent Runs', 'runs')) +
        group(nav('profiles', 'Agent profiles') + nav('machines', 'Machines') + nav('tokens', 'Tokens')) +
        group(nav('emergency-stop', pvInstallationTitle('emergency-stop'), 'power'))

    case 'new-product':
      return heading(title) +
        group(nav('install-discover', 'Start with an idea', 'lamp') + nav('install-intake', 'Use saved Sources', 'sources') +
          nav('install-import', 'Bring in a Product', 'upload')) +
        group(nav('install-plan', 'Plan a Product') + nav('install-restore', 'Restore a Product'))
    case 'install-discover':
      return heading(title) + field('discoveryName', 'Product name', 'Atlas') +
        field('discoveryIdea', 'What do you want to accomplish?', 'Help people find a walk near home.') +
        group(system()) + draft('ideaSaved', 'First conversation', 'Draft saved here. No agent started.', ['discoveryName', 'discoveryIdea'])
    case 'install-import':
      return heading(title) + note('Study the repository first. Review the draft specification in Sources before planning work.') +
        field('importLocation', 'Repository or local folder', 'projects/atlas') +
        note('Reading a repository with an agent can use credits.') + group(system()) +
        draft('importStudy', 'Repository study', 'Study preview only. No repository was opened.', ['importLocation'])
    case 'install-plan':
      return heading(title) + note('Begin with a plan when you already know what to build.') +
        group(nav('install-plan-spec', 'From a specification', 'report') + nav('install-plan-repo', 'From a repository', 'sources'))
    case 'install-plan-spec':
    case 'install-plan-repo': {
      const repo = page === 'install-plan-repo'
      return heading(title) + field(page + '-name', 'Product name', 'Atlas') +
        (repo ? field('planRepo', 'Repository or local folder', 'projects/atlas') : field('planSpec', 'Specification', 'Describe what the first release should do.')) +
        group(pair(['Start', 'Paused']) + pair(['Agent', agent])) +
        draft(page + '-saved', 'Planning draft', 'Plan saved in this study. No work started.', [page + '-name', repo ? 'planRepo' : 'planSpec'])
    }
    case 'install-restore':
      return heading(title) + group(pair(['Atlas', 'Missing locally'])) +
        note('Bring back its record from the original remote. The saved Product keeps its settings.') +
        review('exampleRestore', 'Review restore', 'Restore Atlas from its original remote on this machine.', 'Restore simulated. Nothing was downloaded.')

    case 'uploads':
      return heading(title) + group(nav('install-intake', 'Awaiting a Product', 'sources')) +
        group(label('Recent') +
          nav('install-review', 'Search walkthrough', 'report', '', state.proposalApplied ? 'Applied in study' : 'Lantern · Review proposal') +
          nav('install-retry', 'Field notes', 'report', '', state.uploadRetry ? 'Retry simulated' : 'Grove · Reading failed'))
    case 'install-intake':
      return heading(title) + note('Keep material here until you know which Product it belongs to.') +
        group(label('Trail notes') + fact('“Show me walks I can finish before sunset.”')) +
        review('organizeNotes', 'Organize with Agent', 'The system default agent reads the notes and may propose a Product. This can use credits.', 'Sample proposal ready in this study.') +
        (state.organizeNotes ? group(nav('install-discover', 'Start a walking guide', 'lamp')) : '')
    case 'install-review':
      return label('Lantern · Proposal') + heading(title) + fact('“When I misspell a name, it looks like the list is still loading.”') +
        note('Show a message when the search returns no matches.') +
        review('proposalApplied', 'Review changes', 'Add the check to Find a friend in Lantern. Eligible work could begin immediately.', 'Proposal applied in the study only.')
    case 'install-retry':
      return label('Grove · Upload') + heading(title) + note('The original was saved. The agent could not read the recording.') +
        review('uploadRetry', 'Retry with Agent', 'Ask the system default agent to read this recording again. Credits can apply.', 'Retry simulated. The recording stayed local.')

    case 'install-agent-runs':
      return heading(title) + note('Conversations outside a Product.') +
        group(nav('install-run', 'Prepare a Product', 'runs', '', 'Products · Finished') +
          nav('install-profile-run', 'Draft a writing profile', 'runs', '', 'Agent profiles · Finished'))
    case 'install-run':
      return label('Products · Finished') + heading(title) + fact('“How could I turn these trail notes into a Product?”') +
        note('The agent suggested starting a walking guide with one neighborhood and testing the time estimates.') +
        group(nav('install-intake', 'Trail notes', 'sources') + nav('install-discover', 'Start with an idea', 'add'))
    case 'install-profile-run':
      return label('Agent profiles · Finished') + heading('Draft a writing profile') + fact('“Use Claude with Sonnet for drafting.”') +
        pair(['Command', 'claude --model sonnet']) + group(nav('profiles', 'Agent profiles', 'lamp'))

    case 'profiles':
      return heading(title) + group(system()) +
        group((state.profileDeleted ? '' : nav('install-profile', profile, 'lamp', '', command)) +
          nav('install-profile-add', 'Add profile', 'add')) +
        group(nav('install-profile-run', 'Profile history', 'runs'))
    case 'install-profile':
      return heading(profile) + field('profileName', 'Name', 'Writing') +
        field('profileCommand', 'Command and optional model', 'claude --model sonnet') +
        draft('profileSaved', 'Profile', 'Profile saved in the study.') + group(system()) +
        (selected ? '' : review('profileDeleted', 'Delete profile', 'Remove this sample profile from the list. Products keep their current settings.', 'Profile removed in the study.'))
    case 'install-profile-add':
      return heading(title) + field('newProfileName', 'Profile name', 'Review') +
        field('newProfileCommand', 'Command and optional model', 'codex') +
        note('Leave passwords and API keys out of the command.') +
        draft('newProfileSaved', 'Profile', 'Draft saved here. No command was run.', ['newProfileName', 'newProfileCommand'])
    case 'install-default':
      return heading(title) + group(pair(['Current agent', agent])) +
        note('Applies to Sources, conversations outside a Product and new Products. Existing Products keep their settings.') +
        (selected ? review('configuredDefault', 'Use configured agent', 'Return to Codex for new work.', 'Codex selected for this study.') :
          state.profileDeleted || state.configuredDefault ? group(nav('install-profile-add', 'Add profile', 'add')) :
          review('profileDefault', 'Make system default', 'Use ' + profile + ' for new work.', 'Default changed in the study only.'))

    case 'machines':
      return heading(title) + group(nav('install-local', 'This machine', 'runs', '', 'Connected') +
        nav('install-studio', 'Studio', 'runs', '', state.studioEnded ? 'Ended' : 'Connected')) +
        group(nav('install-machine-add', 'Add a machine', 'add'))
    case 'install-machine-add':
      return heading(title) + field('runnerName', 'Machine name', 'Loft') +
        note('The live setup shows the runner command only once.') +
        draft('runnerSaved', 'Machine setup', 'Draft saved. No machine or credential was created.', ['runnerName'])
    case 'install-local':
    case 'install-studio': {
      const here = page === 'install-local'
      if (!here && state.studioEnded) return heading(title) + note('Runner ended in this study.')
      return heading(title) + pair(['Status', 'Connected']) + group(nav(page + '-limits', 'Limits')) +
        group(label('Lines') + (local === here ? nav('install-line', mainLine, 'activity') : note('No lines assigned.'))) +
        (!here && local ? review('studioEnded', 'End runner', 'Studio will lose access to this installation.', 'Runner disconnected in the study only.') : '')
    }
    case 'install-local-limits':
    case 'install-studio-limits':
      return heading(title) + field(page + '-runs', 'Runs at once', '2') + field(page + '-memory', 'Memory kept free in MB', '2048') +
        field(page + '-disk', 'Disk kept free in MB', '8192') +
        (page === 'install-studio-limits' ? field('lostAfter', 'Minutes before marking lost', '5') : '') +
        draft(page + '-saved', 'Limits', 'Limits saved in this study.')
    case 'install-line':
      return label('Machine assignment') + heading(mainLine) + pair(['Runs on', local ? 'This machine' : 'Studio']) +
        (local ? note('Line moved in the study.') :
          review('lineMoved', 'Move to this machine', 'Moving this line stops its agents and pushes its work. Its next session starts here.', 'Move simulated. No agent stopped.'))

    case 'tokens':
      return heading(title) + group(nav('install-token', 'Proofreader', 'link', '', state.tokenRevoked ? 'Revoked' : 'Folio · Main') +
        nav('install-token-add', 'Make a token', 'add')) + group(nav('install-setup', 'Setup links'))
    case 'install-token':
      return heading(title) + pair(['Product', 'Folio']) + pair(['Line', 'Main']) +
        (state.tokenRevoked ? note('Revoked in this study.') :
          review('tokenRevoked', 'Revoke access', 'The agent using this token will lose access to Folio.', 'Access revoked in the study only.'))
    case 'install-token-add':
      return heading(title) + field('tokenName', 'Name', 'Catalog checks') +
        group(pair(['Product', 'Folio']) + pair(['Line', 'Main'])) +
        note('A token grants access to one line of one Product. Its value appears once.') +
        draft('tokenDraft', 'Token scope', 'Scope saved here. No token was issued.', ['tokenName'])
    case 'install-setup':
      return heading(title) + pair(['Unused links', '0']) + note('Using a setup link replaces the password and ends existing sign-ins.')
    case 'emergency-stop':
      return label('Simulation only') + heading(title) +
        fact('All Products would pause, including idle ones. All Runs would end. DEV would stay up and could still cost money.') +
        note('Resume each Product separately.') +
        act('demoHalt', 'Review shutdown', 'Shutdown would pause all Products and end all Runs. DEV would stay up. This simulation leaves your installation unchanged.', 'Simulate shutdown', 'Shutdown simulated. No work was stopped.')
    default:
      return ''
  }
}
