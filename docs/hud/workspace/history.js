// The recorded result and the follow-up Run have separate identities.
const pvHistoryNames = {
  activity: 'Activity',
  'past-history': 'History',
  'past-change': 'Change details',
  'past-origin': 'Original request',
  'past-outside': 'From outside',
  'past-outside-note': 'Outside work',
  runs: 'Runs',
  run: 'Recorded Run',
  'past-input': 'Request and reply',
  'past-package': 'Agent package',
  'past-trace': 'Run trace',
  'past-live': 'Live Run',
  'past-live-package': 'Agent package',
  'past-progress': 'Progress',
  'past-stop': 'Stop Run',
  'work-details': 'Work details',
  'past-holds': 'What could stop work',
  report: 'Report',
  'past-snapshot': 'Earlier report'
}

function pvHistoryTitle(page) {
  return Object.hasOwn(pvHistoryNames, page) ? pvHistoryNames[page] : ''
}

function pvHistory(ui) {
  const {page, p, product, nav, group, label, heading, note, fact, pair, button, act, state, field, form, safe} = ui
  const name = pvHistoryTitle(page)
  if (!name) return ''
  const sample = {
    lantern: {
      feature: 'Find a friend', change: 'Show matching readers as you type',
      reason: 'The reader had to type an entire name before any matches appeared.',
      before: 'Search after submitting the name.', after: 'Show results after each letter.',
      check: 'Timed a reader sharing one book with Sam.', result: '15 seconds over target',
      next: 'Compare the current picker with recent contacts using sample names.',
      previous: 'The picker found the intended friend. Nobody had timed the full trip yet.',
      finished: '1 of 2', spent: '$20', elapsed: '38%', forecast: '3 days',
      hold: 'The picker test uses sample names. Remembering real recipients requires your approval.',
      live: {id: 'RUN-43', session: 'find', title: 'Test recent contacts',
        progress: 'The agent ran the original picker twice. It is now testing a list of fictional contacts.',
        remaining: 'Compare the time to choose Sam and check that the right Sam receives the book.'}
    },
    grove: {
      feature: 'Shared baskets', change: 'Keep both growers’ edits',
      reason: 'Saving a second entry could erase the other grower’s count.',
      before: 'Replace the entire basket.', after: 'Apply each entry separately.',
      check: 'Two growers edited the same baskets from separate phones.', result: 'Online test passed',
      next: 'Verify that offline edits arrive exactly once after reconnecting.',
      previous: 'One grower could save a basket. The two-phone test was still pending.',
      finished: '0 of 1', spent: '$3', elapsed: '4%', forecast: 'Too early to tell',
      hold: 'The offline check can continue. Both test phones need to reconnect before the grower counts can be verified.',
      live: {id: 'RUN-19', session: 'grove', title: 'Check offline edits',
        progress: 'One phone saved a count offline. The other grower edited the same basket.',
        remaining: 'Reconnect the first phone and compare the two counts.'}
    },
    folio: {
      feature: 'Export a catalog', change: 'Keep captions with artwork',
      reason: 'A page break could leave a caption on the next page.',
      before: 'Allow a break after the image.', after: 'Keep the image and caption together.',
      check: 'Exported the catalog on A4 and US Letter and inspected every caption.', result: 'Both sizes passed',
      next: 'Review the print proof before delivery.',
      previous: 'The A4 sample fit. The US Letter proof still needed review.',
      finished: '1 of 1', spent: '$18', elapsed: '92%', forecast: 'Complete',
      hold: 'No work is waiting on a runner. You can review the proof before updating the catalog.'
    }
  }[product]
  const {live} = sample
  const title = heading(name)
  const details = (...rows) => group(rows.map(pair).join(''))
  const feature = nav('fea-' + p.feature, sample.feature, 'features')
  const recorded = nav('run', p.run, 'runs', '', p.stamp + ' · Finished')
  const current = live ? nav('past-live', live.title, 'activity', '', live.id + ' · Working') : ''
  const change = nav('past-change', sample.change, 'report', '', 'Working branch · a62c981')
  const origin = nav('past-origin', p.source, 'sources', '', 'Original request')
  const outside = state.pastShared ? nav('past-outside-note', 'Outside work', 'report', '', 'Added in this study') : ''
  const runHistory = nav('past-history', 'Full history', 'clock')

  switch (page) {
    case 'activity':
      return label(p.name) + title +
        group(outside + nav('run', p.event, 'runs', '', p.stamp) + change) +
        group(runHistory + nav('past-outside', 'From outside', 'add')) +
        (state.pastSeen ? note('All caught up.') :
          act('pastSeen', 'Mark all as seen', 'Clear the unread marks for these changes in ' + p.name + '.', 'Mark seen', 'Marked as seen in this study.'))
    case 'past-history':
      return label(p.name) + title + group(label('Latest first') + outside + recorded + change + origin) +
        group(nav('past-snapshot', 'Earlier report', 'report') + nav('delivery', 'Versions', 'layers'))
    case 'past-origin':
      return label(p.source) + title + fact(p.quote) + note(p.outcome) +
        group(nav('sources', 'Open Sources', 'sources') + nav('outcomes', 'Review the Outcome', 'target'))
    case 'past-change':
      return label('Working branch · a62c981') + heading(sample.change) +
        note(sample.reason) + group(label('Before') + note(sample.before) + label('After') + note(sample.after)) +
        group(feature + recorded + nav('delivery', 'Check delivery', 'layers'))
    case 'past-outside':
      return label(p.name) + title + note('Bring in work or a decision that happened outside Provost.') +
        (state.pastShared ? group(outside) :
          field('pastMessage', 'What happened?', 'Describe the change and why it matters.') +
          form('pastShared', 'Outside work', 'Save in study', 'Added to this Product’s sample history.', ['pastMessage'])) +
        group(nav('ops-bills', 'Record an outside cost') + runHistory)
    case 'past-outside-note':
      return label(p.name) + title + fact(safe(state.pastMessage || '')) +
        note('Saved here for review. No agent has read this note.') +
        group(nav('requests', 'Discuss with Agent', 'lamp') + runHistory)

    case 'runs':
      return label(p.name) + title + group(current + recorded) +
        group(nav('work-details', 'Work details', 'activity') + nav('sessions', 'Sessions', 'lamp'))
    case 'run':
      return label(p.stamp + ' · Finished') + heading(p.run) + fact(sample.result) +
        group(nav('past-input', 'Request and reply', 'lamp') + nav('past-package', 'Agent package', 'report') +
          nav('past-trace', 'Run trace', 'runs')) +
        group(nav('outcomes', 'Outcome evidence', 'target') + nav('runs', 'All Runs', 'clock'))
    case 'past-input':
      return label(p.stamp) + title + group(label('You') + note(p.question) + label('Agent') + note(p.answer)) +
        group(nav('requests', 'Ask about this result', 'lamp'))
    case 'past-package':
    case 'past-live-package': {
      const now = page === 'past-live-package' && live
      return label((now ? live.id : p.stamp) + ' · ' + p.name) + title +
        group(label('Assignment') + note(now ? sample.next : p.question) + label('Success means') + note(p.outcome)) +
        group(feature + nav('sources', p.source, 'sources') + nav('ops-instructions', 'Standing instructions', 'report'))
    }
    case 'past-trace':
      return label(p.stamp + ' · Finished') + title + note(sample.check) + details(...p.metrics) +
        group(label('Checked version') + change + nav('ops-checks', 'Build and release checks', 'check')) +
        note('The test recorded its result without changing the working branch.')
    case 'past-live':
      if (!live) return heading('No active Run') + group(recorded)
      return label(live.id + ' · Working') + heading(live.title) + note(live.progress) +
        group(button('session', live.session, 'Enter session', 'pv-nav') +
          nav('past-progress', 'Progress', 'activity') + nav('past-live-package', 'Agent package', 'report')) +
        group(nav('past-stop', 'Stop Run', 'info'))
    case 'past-progress':
      return label(live ? live.id : p.stamp) + title + note(live ? live.progress : p.event) +
        group(label('Next') + note(live ? live.remaining : sample.next)) + group(feature + recorded)
    case 'past-stop':
      if (!live) return heading('No active Run') + group(recorded)
      return label('Simulation only') + heading('Stop ' + live.id + '?') + note(live.title) +
        fact('This would end the current attempt. Eligible work can start again.') +
        act('pastStop', 'Review stop', 'Only ' + live.id + ' in ' + p.name + ' would end. Other work would continue.', 'Simulate stop', 'Review complete. The sample Run is unchanged.')
    case 'work-details':
      return label(p.name) + title + note(live ? live.progress : 'No Runs are working. The print proof is ready for review.') +
        group(current + nav('past-holds', 'What could stop work', 'info') + nav('tasks', 'Tasks', 'tasks')) +
        group(nav('ops-limits', 'Run limits') + nav('ops-spending', 'Cost and limits') + nav('machines', 'Machines'))
    case 'past-holds':
      return title + fact(sample.hold) +
        group(nav('needs', 'Needs you', 'info') + nav('ops-limits', 'Run limits', 'clock') + nav('machines', 'Machines', 'runs'))

    case 'report':
      return label(p.name + ' · Current') + title + fact(p.event) +
        details(['Features done', sample.finished], ['Spent', sample.spent], ['Time used', sample.elapsed],
          ['Velocity', p.velocity], ['Pace', p.pace], ['Time left', sample.forecast]) +
        note(sample.next) + group(nav('measures', 'Measures', 'activity') + nav('past-snapshot', 'Earlier report', 'clock'))
    case 'past-snapshot':
      return label(p.name + ' · Before ' + p.stamp) + title + fact(sample.previous) +
        group(nav('report', 'Current report', 'report') + recorded)
    default:
      return ''
  }
}
