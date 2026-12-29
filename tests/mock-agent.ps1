param([string]$Provider)
$ErrorActionPreference = 'Stop'
function Send-Frame($frame) {
    [Console]::WriteLine((ConvertTo-Json -InputObject $frame -Compress -Depth 20))
}
while ($null -ne ($line = [Console]::ReadLine())) {
    $request = ConvertFrom-Json -InputObject $line
    if ($Provider -eq 'claude') {
        if ($request.type -eq 'control_request') {
            Send-Frame @{type='control_response';response=@{request_id=$request.request_id;subtype='success';response=@{models=@(@{value='default';supportedEffortLevels=@('high')})}}}
        }
        if ($request.type -eq 'user') {
            if ($request.message.content[0].text -ne 'Prueba') {exit 1}
            Send-Frame @{type='result';subtype='success'}
        }
        continue
    }
    if ($Provider -eq 'pi') {
        $data = switch ($request.type) {
            'get_state' { @{model=@{provider='local';id='test'};thinkingLevel='high'} }
            'get_available_models' { @{models=@(@{provider='local';id='test';reasoning=$true})} }
            'set_model' { if ($request.modelId -ne 'test') {exit 1}; @{} }
            'set_thinking_level' { if ($request.level -ne 'high') {exit 1}; @{} }
            'prompt' { if ($request.message -ne 'Prueba') {exit 1}; @{} }
        }
        Send-Frame @{type='response';id=$request.id;success=$true;data=$data}
        if ($request.type -eq 'prompt') {Send-Frame @{type='agent_end'}}
        continue
    }
    if ($request.method -eq 'initialized') {continue}
    $params = $request.params
    $result = switch ($request.method) {
        'initialize' { @{protocolVersion=1} }
        'account/read' { @{} }
        'model/list' { @{data=@(@{model='local/test';isDefault=$true;supportedReasoningEfforts=@(@{reasoningEffort='high'})})} }
        'thread/start' { if ($params.model -ne 'local/test') {exit 1}; @{thread=@{id='thread'}} }
        'turn/start' { if ($params.input[0].text -ne 'Prueba' -or $params.effort -ne 'high') {exit 1}; @{turn=@{id='turn'}} }
        'session/new' { @{sessionId='session';models=@{availableModels=@(@{modelId='local/test'})};configOptions=@(@{id='thinking';type='select';category='thought_level';options=@(@{value='high'})})} }
        'session/set_model' { if ($params.modelId -ne 'local/test') {exit 1}; @{} }
        'session/set_config_option' { if ($params.value -ne 'high') {exit 1}; @{configOptions=@(@{id='thinking';type='select';category='thought_level';currentValue='high'})} }
        'session/prompt' { if ($params.prompt[0].text -ne 'Prueba') {exit 1}; @{stopReason='end_turn'} }
        default {exit 1}
    }
    Send-Frame @{id=$request.id;result=$result}
    if ($request.method -eq 'turn/start') {
        Send-Frame @{method='turn/completed';params=@{threadId='thread';turn=@{id='turn';status='completed'}}}
    }
}
