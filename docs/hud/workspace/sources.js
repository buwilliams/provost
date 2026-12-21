// Fictional examples for the right rail. A Source keeps the reader's words
// separate from the agent's suggestion and the editable specification.
const pvSourceExamples = {
  lantern: {
    location: 'Interview 3 · Sharing',
    before: '“I usually lend the next book to someone in my reading group.”',
    after: '“Two of them are named Sam. I need to know which one I picked.”',
    change: 'Distinguish namesakes',
    proposal: 'Show a second identifier when two friends have the same name. Check that the reader can confirm the intended Sam before sharing.',
    feature: 'Find a friend',
    rule: 'Start the clock when the reader opens Share. Stop when the intended friend receives the book.'
  },
  grove: {
    location: 'Packing shed · Page 2',
    before: '“I record what we pick and Kai records what we pack.”',
    after: '“Sometimes my phone loses signal before I finish.”',
    change: 'Flag unsent edits',
    proposal: 'Show which basket edits are still on the phone. Clear the mark after the other grower can see the edit.',
    feature: 'Shared baskets',
    rule: 'Count each entry once, including edits that arrive after a grower reconnects.'
  },
  folio: {
    location: 'Print brief · Page 1',
    before: '“Some of our artists have very long titles.”',
    after: '“We print a few copies in large type for the gallery.”',
    change: 'Check large print',
    proposal: 'Add a large-print proof to the review. Check each caption against its image on both paper sizes.',
    feature: 'Export a catalog',
    rule: 'Print the entire catalog on A4 and US Letter. Every image must keep its caption on the same page.'
  }
}

function pvSourcesTitle(page) {
  return ({
    sources: 'Sources',
    docs: 'Documents',
    'source-original': 'Original',
    'source-passage': 'Passage',
    'source-review': 'Proposal',
    'source-revise': 'Request changes',
    'source-add': 'Add Sources',
    'source-note': 'Note',
    'source-link': 'Link',
    'source-files': 'Files',
    'source-spec': 'Specification',
    'source-document': 'Document'
  })[page] || ''
}

function pvSources(ui) {
  const {page,p,product,nav,group,label,heading,note,fact,act,state,field,form,safe,record,files,button} = ui
  const example = pvSourceExamples[product]
  const saved = state.savedSources || []
  const status = state.sourceApplied ? 'Applied' : state.sourceDismissed ? 'Dismissed' : state.sourceRevised ? 'Revision requested' : ''
  const prefix = label(safe(record))
  const review = nav('source-review',status || 'Review proposal','lamp','',example.change)
  const original = nav('source-original',p.source,'report')
  const added = (id,text,icon) => state[id+'Saved'] ? nav('source-'+id,text,icon) : ''
  switch (page) {
    case 'sources':
      return prefix + heading('Sources') +
        group(review) +
        group(original + added('note','Your note','report') + added('link','Web reference','link') +
          (saved.length || files.length ? nav('source-files','Files','sources',saved.length+files.length) : '') +
          nav('docs','Documents','sources')) +
        group(nav('source-add','Add Sources','add') + nav('uploads','Uploads','upload'))
    case 'source-original':
      return label('Original') + heading(p.source) + fact(p.quote) +
        group(nav('source-passage','Read in context','report','',example.location)) +
        group(label('Linked work') + nav('outcomes',p.outcome,'target') +
          nav('fea-'+p.feature,example.feature,'features')) +
        group(review)
    case 'source-passage':
      return label(example.location) + heading(p.source) +
        note(example.before) + fact(p.quote) + note(example.after) +
        group(nav('outcomes',p.outcome,'target'))
    case 'source-review':
      return label(status || 'Proposed change') + heading(example.change) + note(example.proposal) +
        group(original) +
        (state.sourceApplied ? group(nav('fea-'+p.feature,example.feature,'features')) :
          state.sourceDismissed ? note('The original is still in Sources.') :
          state.sourceRevised ? fact(safe(state.revision)) + note('The earlier proposal is on hold.') :
          group(act('sourceApplied','Apply proposal',
            'Add this work to '+p.name+'. Eligible work can start immediately in Provost.',
            'Apply','Proposal applied in the study.') +
            nav('source-revise','Request changes','report') +
            act('sourceDismissed','Dismiss proposal','Keep the original and leave the work as it is.',
              'Dismiss','Proposal dismissed.')))
    case 'source-revise':
      return label(example.change) + heading('Request changes') +
        (state.sourceRevised ? fact(safe(state.revision)) + note('Revision requested.') :
          field('revision','What should change?','Describe what the agent missed.') +
          note('A revision uses the default agent and may use credits in Provost.') +
          form('sourceRevised','Request changes','Request changes','Revision requested in the study.',['revision']))
    case 'source-add':
      return prefix + heading('Add Sources') +
        group(nav('source-note',state.noteSaved ? 'Your note' : 'Write a note','report') +
          nav('source-link',state.linkSaved ? 'Web reference' : 'Save a link','link') +
          nav('source-files','Files','upload')) +
        note('Drop files anywhere in this rail.')
    case 'source-note':
    case 'source-link': {
      const link = page === 'source-link'
      const key = link ? 'link' : 'note'
      const text = link ? 'Web reference' : 'Note'
      return prefix + heading(text) +
        (state[key+'Saved'] ?
          fact(safe(state[key])) +
          group(act(key+'Organized','Organize with Agent',
            'The default agent can suggest work for '+p.name+'. In Provost this may use credits.',
            'Organize','Organization requested in the study.')) :
          field(key,link ? 'Web address' : 'What should the agent know?',link ? 'https://example.org' : 'Write a note…') +
          (link ? note('Provost saves the address. Paste the contents as a note for the agent to read.') : '') +
          form(key+'Saved','Save '+text.toLowerCase(),'Save only','Saved in the study.',[key]))
    }
    case 'source-files':
      return prefix + heading('Files') +
        (files.length ? note('This study keeps names only. In Provost the default agent organizes files and may use credits.') +
          act('source-file-save','Save and organize','Save these files to '+safe(record)+' and request a proposal.',
            'Save in study','Names added to Sources.') : button('files','','Choose files','pv-nav')) +
        (saved.length ? group(label('Saved in this study') + saved.map(name=>note(safe(name))).join('')) : '')
    case 'docs':
      return prefix + heading('Documents') +
        group(nav('source-spec','Specification','report') +
          (state.documentSaved ? nav('source-document',safe(state.documentTitle),'report') :
            nav('source-document','Add document','add')))
    case 'source-spec':
      return label('Specification') + heading(p.outcome) +
        group(label('Acceptance') + note(example.rule)) +
        group(original + nav('requests','Discuss with Agent','lamp'))
    case 'source-document':
      return prefix + (state.documentSaved ? heading(safe(state.documentTitle)) + note(safe(state.documentText)) :
        heading('Add document') + field('documentTitle','Title','Working notes') +
        field('documentText','Contents','Write the first draft…') +
        form('documentSaved','Add document','Save document','Document added in the study.',['documentTitle','documentText']))
    default:
      return ''
  }
}
