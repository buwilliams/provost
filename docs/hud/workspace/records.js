// A list is for choosing. A record answers the first question, then offers the next level.
function pvReleaseName(id){
  return {lantern:'Reader sharing',grove:'Market day',folio:'Gallery edition'}[id]
}

function pvRecordTitle(page,p,features) {
  const [kind,key]=page.split('-')
  if(['fea','task','progress','attempts','evidence'].includes(kind)){
    const f=features[key]
    if(!f)return ''
    return {fea:f.name,task:f.task,progress:'Progress',attempts:'Attempts',evidence:'Evidence'}[kind]
  }
  const titles={
    home:p.name,manage:'Manage Product',needs:'Needs you','all-needs':'All Products',decision:'Decision',
    answer:'Reply',earlier:'Earlier decisions',sessions:'Sessions',saved:'Saved conversation',
    outcomes:'Outcomes',outcome:'Outcome',acceptance:'Acceptance',releases:'Releases',release:'Release',
    checks:'Release checks',tasks:'Tasks',features:'Features','filter-tasks':'Filter Tasks',
    'feature-reviews':'Investigations',requests:'Requests','new-request':'New request',
    'record-actions':'Record actions',edit:'Change record','work-controls':'Work controls',
    'new-feature':'Add Feature','new-task':'Add Task','new-release':'Add Release','new-outcome':'Add Outcome'
  }
  return Object.hasOwn(titles,page)?titles[page]:''
}

function pvRecords(ui){
  const {page,p,product,session,productSessions,sessionInfo,features,scope,record,nav,group,label,heading,
    note,fact,pair,state,button,act,form,field,safe,icon,lantern}=ui
  if(!pvRecordTitle(page,p,features))return ''
  const entries=[p.feature,p.second].filter(Boolean)
  const main=p.feature
  const key=page.split('-')[1]||main
  const f=features[key]||features[main]
  const hasDecision=p.decision && !state.decisionSaved && !state.deferred
  const closed=product==='folio'
  const release=pvReleaseName(product)
  const result={lantern:'15 seconds over target',grove:'Offline work unverified',folio:'Both sizes passed'}[product]
  const featureRow=k=>nav('fea-'+k,features[k].name,'','',state['paused-fea-'+k]?'Paused':features[k].state)
  const taskRow=k=>nav('task-'+k,features[k].task,'','',features[k].state+' · '+features[k].name)
  const run=()=>nav('run',p.run,'runs','',p.stamp)
  const controls=()=>group(nav('record-actions','Record actions','sliders'))
  const add=type=>group(nav('new-'+type,'Add '+type[0].toUpperCase()+type.slice(1),'add'))
  const created=type=>(state.created||[]).filter(item=>item.type===type).map(item=>pair([safe(item.name),'Draft'])).join('')
  const requestNav=()=>nav('requests','Requests','report')
  const openSession=id=>button('session',id,'<span>'+sessionInfo(id).title+'<small>'+
    (sessionInfo(id).ready?'Ready':'Working')+'</small></span>'+icon(id===session?'check':'next'),'pv-nav')
  const waiting=scope==='home'?state['paused-home']:state['paused-'+scope]
  const togglePause=()=>waiting?
    act('started-'+scope,'Start work','Resume eligible work on '+safe(record)+'. Other holds still apply. Resuming can use credits.',
      'Start in study','Work marked active in the study.'):
    act('paused-'+scope,'Pause work','Pause work on '+safe(record)+'. If a Run is shared, the whole Run waits.',
      'Pause in study','Work marked paused in the study.')
  switch(page){
    case 'home':
      return (hasDecision?group(nav('needs','Needs you','info','1')):'')+
        (waiting?fact('Work is paused.'):'')+
        group(nav('outcomes','Outcomes','target')+nav('releases','Releases','layers')+
          nav('features','Features','features')+nav('tasks','Tasks','tasks'))+
        group(nav('sources','Sources','sources')+nav('activity','Activity','activity')+nav('runs','Runs','runs'))+
        group(nav('manage','Manage Product','sliders'))
    case 'manage':
      return heading('Manage '+p.name)+
        group(nav('work-controls','Work controls','tasks')+nav('measures','Measures','activity')+
          nav('variations','Variations','layers')+nav('delivery','Delivery','upload'))+
        group(nav('docs','Documents','report')+requestNav()+nav('settings','Settings','sliders'))
    case 'work-controls':
      return heading('Work controls')+pair(['Work',waiting?'Paused':'Active'])+
        group(togglePause()+nav('work-details','Work details')+nav('ops-limits','Run limits'))+
        group(nav('needs','Needs you')+requestNav())
    case 'all-needs':
      return label('All Products')+heading('Needs you')+
        (lantern.decisionSaved||lantern.deferred?note('No open decisions.'):
          group(button('all-needs','','<span>Lantern<small>May Lantern remember recent recipients?</small></span>'+icon('next'),'pv-nav')))
    case 'needs':
      return heading('Needs you')+
        (hasDecision?group(label('Decision')+nav('decision',p.decision,'','','Find a friend')):
          note('No open decisions for '+p.name+'.'))+
        group(nav('earlier','Earlier decisions','clock'))
    case 'earlier':
      return heading('Earlier decisions')+
        (p.decision&&!hasDecision?group(nav('decision',p.decision,'','',state.deferred?'Deferred':'Answered')):'')+
        group(label('Previous answer')+note('Which examples should the checks use?')+fact('Use the fictional examples in the specification.'))
    case 'decision':
      if(!p.decision)return heading('No decision pending')
      return label('Find a friend')+heading(p.decision)+note(p.why)+
        group(nav('fea-find','Find a friend','features')+nav('source-original','Reader interviews','report'))+
        (state.decisionSaved||state.deferred?
          fact(state.deferred?'Deferred for now.':safe(state.answer))+
          act('reopenDecision','Reopen decision','Ask for a new answer to this question.','Reopen','Decision reopened.'):
          group(nav('answer','Answer','report')+act('deferred','Decide later','Keep this under Earlier decisions until you reopen it.','Defer','Decision deferred.')))
    case 'answer':
      return heading('Answer')+note(p.decision||'No decision pending.')+
        (state.decisionSaved?fact(safe(state.answer)):
          field('answer','Your decision','Only on this device, for seven days.')+
          form('decisionSaved','Answer','Save answer in study','Answer saved in this study.',['answer']))
    case 'outcomes':
      return heading('Outcomes')+group(nav('outcome',p.outcome,'','',result)+created('outcome'))+add('outcome')
    case 'outcome':
      return label(closed?'Achieved':'Outcome')+heading(p.outcome)+fact(p.event)+
        group(nav('acceptance','Intent and evidence','target','',result))+
        group(label('Features')+entries.map(featureRow).join(''))+controls()
    case 'acceptance':
      return label('Acceptance')+heading(result)+group(label('What you wanted')+note(p.outcome))+
        group(label('What happened')+note(p.answer)+p.metrics.map(pair).join(''))+
        (product==='grove'?fact('A live connection worked. The offline requirement is still untested.'):'')+
        group(run()+nav('new-request','Add evidence','add'))
    case 'releases':
      return heading('Releases')+group(nav('release',release,'','',closed?'Met':'Open')+created('release'))+add('release')
    case 'release':
      return label(closed?'Release met':'Open release')+heading(release)+
        fact(closed?'All linked work and checks passed. Delivery is separate.':result+'. The Release remains open.')+
        group(nav('checks','Release checks','tasks')+nav('outcome',p.outcome,'target')+nav('delivery','Delivery','upload'))+controls()
    case 'checks':
      return heading('Release checks')+
        group(entries.map(k=>pair([features[k].name,features[k].state])).join('')+
          pair(['Full suite',closed?'Passed':'Pending'])+pair(['Acceptance',closed?'Passed':'Open']))+
        group(nav('acceptance','Acceptance evidence')+nav('ops-checks','Latest build')+run())
    case 'features':
      return heading('Features')+group(entries.map(featureRow).join('')+created('feature'))+add('feature')+
        group(nav('feature-reviews','Investigations','activity'))
    case 'feature-reviews':
      return heading('Investigations')+note(closed?'No active investigations.':'The coordinating agent is trying another approach.')+
        group(nav('attempts-'+main,features[main].name,'clock','','Review attempts'))
    case 'fea-'+key:
      return label('Feature · '+(waiting?'Paused':f.state))+heading(f.name)+note(f.description)+
        group(nav('evidence-'+key,'Evidence','report')+nav('progress-'+key,'Progress','activity')+
          nav('task-'+key,'Task','tasks','',f.task)+nav('sources','Sources','sources'))+controls()
    case 'evidence-'+key:
      return label('Evidence')+heading(f.result)+group(f.facts.map(pair).join(''))+note(f.note)+
        group(run()+nav('acceptance','Outcome evidence','target'))
    case 'progress-'+key:
      return label(f.name)+heading('Progress')+fact(f.result)+
        note(f.state==='Complete'?'The latest check passed.':f.note)+
        group(nav('attempts-'+key,'Attempts','clock')+nav('task-'+key,f.task,'tasks'))
    case 'attempts-'+key:
      return label(f.name)+heading('Attempts')+
        (f.state!=='Complete'?group(label('In progress')+nav('past-live',f.task,'runs')):'')+
        group(label('Last result')+note(f.result)+nav('evidence-'+key,'See evidence','report')+run())
    case 'tasks': {
      const visible=entries.filter(k=>!state.activeOnly||features[k].state!=='Complete')
      return heading('Tasks')+group((visible.map(taskRow).join('')||note('No open Tasks.'))+created('task'))+add('task')+
        group(nav('filter-tasks','Filter','sliders','',state.activeOnly?'Open Tasks':'All Tasks'))
    }
    case 'filter-tasks':
      return heading('Show Tasks')+group(
        button('filter','all','All Tasks'+(!state.activeOnly?icon('check'):''),'pv-nav')+
        button('filter','active','Open Tasks'+(state.activeOnly?icon('check'):''),'pv-nav'))
    case 'task-'+key:
      return label('Task · '+f.state)+heading(f.task)+group(pair(['Owner','Coordinator'])+pair(['Goal',f.goal]))+
        group(nav('fea-'+key,f.name,'features')+nav('evidence-'+key,'Evidence','report')+
          (f.state==='Complete'?run():nav('past-live','Current Run','runs')))+controls()
    case 'record-actions':
      return label('Record actions')+heading(record)+
        group(nav('edit','Change record','report')+nav('docs','Documents','sources')+
          nav('new-task','Add Task','add')+requestNav()+
          (scope==='outcome'||scope.startsWith('fea-')?nav('variations','Variations','layers'):''))+
        group((scope.startsWith('task-')?'':togglePause())+
          act('delete-'+scope,'Review deletion','In Provost, deleting '+safe(record)+' removes it from current views and retains its history. The study leaves this record intact.','Simulate deletion','Deletion preview complete.'))
    case 'edit':
      return label('Change record')+heading(record)+
        field('change-'+scope,'Proposed change','What needs to change?')+
        form('changeSaved-'+scope,'Change','Save draft','Draft saved in this study.',['change-'+scope])
    case 'new-feature':case 'new-task':case 'new-release':case 'new-outcome':{
      const type=page.slice(4)
      return label(safe(record))+heading(pvRecordTitle(page,p,features))+
        field(type+'Name','Name','Give the work a short name')+
        form(type+'Added','New work','Save draft','Draft added to the list in this study.',[type+'Name'])
    }
    case 'requests':
      return label(safe(record))+heading('Requests')+group(nav('new-request','New request','add'))+
        (state.requests?.length?state.requests.map(q=>group(label(safe(q.about))+note(safe(q.text)))).join(''):
          note('No requests queued for '+p.name+'.'))
    case 'new-request':
      return heading('New request')+pair(['About',safe(record)])+
        field('request','Message','Describe what to check.')+
        form('requestSaved','Request','Queue in study','Added to the sample queue.',['request'])
    case 'sessions':
      return label(p.name)+heading('Sessions')+group(productSessions().map(openSession).join(''))+
        group(button('new-session','',icon('add')+'New session','pv-nav')+
          nav('runs','View Runs','runs')+requestNav())+
        group(label('Saved')+nav('saved',p.source,'report','','Earlier discussion'))
    case 'saved':
      return label('Earlier discussion')+heading(p.source)+fact(p.quote)+
        group(run()+button('restore-example','','Resume in study','pv-submit'))
  }
}
