'use client'

import React, { useState, useEffect } from 'react'
import Button from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { toast } from 'sonner'
import { PageTitle } from '@/components/ui/typography'
import { run } from '@/lib/utils'
import { HTTPRequest, HTTPResponse } from '@/app/http/api'

interface WSDLService {
  name: string
  ports: Array<{
    name: string
    address: string
    binding: {
      name: string
      operations: Array<{
        name: string
        input: any
        output: any
      }>
    }
  }>
}

interface Environment {
  name: string
  variables: Array<{
    key: string
    value: string
    enabled: boolean
  }>
}

interface WSDLService {
  name: string
  ports: Array<{
    name: string
    address: string
    binding: {
      name: string
      operations: Array<{
        name: string
        input: any
        output: any
      }>
    }
  }>
}

interface Environment {
  name: string
  variables: Array<{
    key: string
    value: string
    enabled: boolean
  }>
}

export default function SoapPage() {
  const [wsdlPath, setWsdlPath] = useState('')
  const [services, setServices] = useState<WSDLService[]>([])
  const [selectedService, setSelectedService] = useState('')
  const [selectedPort, setSelectedPort] = useState('')
  const [selectedOperation, setSelectedOperation] = useState('')
  const [soapVersion, setSoapVersion] = useState('1.1')
  const [requestBody, setRequestBody] = useState('')
  const [response, setResponse] = useState<HTTPResponse | null>(null)
  const [loading, setLoading] = useState(false)
  const [environments, setEnvironments] = useState<Environment[]>([])
  const [selectedEnvironment, setSelectedEnvironment] = useState('')

  useEffect(() => {
    loadEnvironments()
  }, [])

  const loadEnvironments = async () => {
    try {
      const envs = await run<Environment[]>('http_get_environments')
      setEnvironments(envs)
    } catch (error) {
      console.error('Failed to load environments:', error)
    }
  }

  const loadWSDL = async () => {
    if (!wsdlPath) {
      toast.error('Please enter a WSDL file path')
      return
    }

    try {
      // For now, we'll simulate loading WSDL - in a real implementation,
      // you'd need a backend command to parse the WSDL file
      toast.info('WSDL loading not yet implemented - this is a placeholder')
    } catch (error) {
      toast.error('Failed to load WSDL: ' + error)
    }
  }

  const generateSOAPRequest = async () => {
    if (!selectedService || !selectedPort || !selectedOperation) {
      toast.error('Please select service, port, and operation')
      return
    }

    try {
      const values: Record<string, string> = {}
      // Parse request body for values - this is a simple implementation
      const lines = requestBody.split('\n')
      lines.forEach(line => {
        const [key, value] = line.split('=')
        if (key && value) {
          values[key.trim()] = value.trim()
        }
      })

      const request = await run<HTTPRequest>('http_generate_soap_request', {
        wsdlPath,
        serviceName: selectedService,
        portName: selectedPort,
        operationName: selectedOperation,
        values,
        soapVersion,
      })

      setRequestBody(request.body || '')
      toast.success('SOAP request generated')
    } catch (error) {
      toast.error('Failed to generate SOAP request: ' + error)
    }
  }

  const sendRequest = async () => {
    if (!requestBody) {
      toast.error('Please generate or enter a SOAP request')
      return
    }

    setLoading(true)
    try {
      const request: HTTPRequest = {
        method: 'POST',
        url: selectedPort ? services.find(s => s.name === selectedService)?.ports.find(p => p.name === selectedPort)?.address || '' : '',
        body: requestBody,
        contentType: 'text/xml; charset=utf-8',
        headers: [
          { key: 'SOAPAction', value: '', enabled: true }
        ],
        query: [],
        isSoap: true,
      }

      const resp = await run<HTTPResponse>('http_send_request', { req: request })
      setResponse(resp)
      toast.success(`Request sent successfully (${resp.status})`)
    } catch (error) {
      toast.error('Request failed: ' + error)
    } finally {
      setLoading(false)
    }
  }

  return (
    <div className="flex gap-4 p-4 h-full">
      <div className="flex-1 space-y-4">
        <PageTitle>SOAP Client</PageTitle>

        <Tabs defaultValue="request" className="w-full">
          <TabsList className="grid w-full grid-cols-4">
            <TabsTrigger value="request">Request</TabsTrigger>
            <TabsTrigger value="wsdl">WSDL</TabsTrigger>
            <TabsTrigger value="environments">Environments</TabsTrigger>
            <TabsTrigger value="history">History</TabsTrigger>
          </TabsList>

          <TabsContent value="request" className="space-y-4">
            <div className="border rounded-lg p-4">
              <h3 className="text-lg font-semibold mb-2">SOAP Request Configuration</h3>
              <p className="text-sm text-muted-foreground mb-4">Configure your SOAP request parameters</p>
              <div className="space-y-4">
                <div className="grid grid-cols-2 gap-4">
                  <div>
                    <Label htmlFor="service">Service</Label>
                    <select
                      id="service"
                      value={selectedService}
                      onChange={(e) => setSelectedService(e.target.value)}
                      className="w-full p-2 border rounded"
                    >
                      <option value="">Select service</option>
                      {services.map(service => (
                        <option key={service.name} value={service.name}>
                          {service.name}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <Label htmlFor="port">Port</Label>
                    <select
                      id="port"
                      value={selectedPort}
                      onChange={(e) => setSelectedPort(e.target.value)}
                      className="w-full p-2 border rounded"
                    >
                      <option value="">Select port</option>
                      {services.find(s => s.name === selectedService)?.ports.map(port => (
                        <option key={port.name} value={port.name}>
                          {port.name}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <Label htmlFor="operation">Operation</Label>
                    <select
                      id="operation"
                      value={selectedOperation}
                      onChange={(e) => setSelectedOperation(e.target.value)}
                      className="w-full p-2 border rounded"
                    >
                      <option value="">Select operation</option>
                      {services.find(s => s.name === selectedService)?.ports
                        .find(p => p.name === selectedPort)?.binding.operations.map(op => (
                        <option key={op.name} value={op.name}>
                          {op.name}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <Label htmlFor="soap-version">SOAP Version</Label>
                    <select
                      id="soap-version"
                      value={soapVersion}
                      onChange={(e) => setSoapVersion(e.target.value)}
                      className="w-full p-2 border rounded"
                    >
                      <option value="1.1">SOAP 1.1</option>
                      <option value="1.2">SOAP 1.2</option>
                    </select>
                  </div>
                </div>

                <div>
                  <Label htmlFor="request-body">Request Parameters (key=value format)</Label>
                  <textarea
                    id="request-body"
                    placeholder="param1=value1&#10;param2=value2"
                    value={requestBody}
                    onChange={(e: React.ChangeEvent<HTMLTextAreaElement>) => setRequestBody(e.target.value)}
                    className="w-full min-h-[200px] p-2 border rounded font-mono text-sm"
                  />
                </div>

                <div className="flex gap-2">
                  <Button onClick={generateSOAPRequest} disabled={!selectedOperation}>
                    Generate SOAP Request
                  </Button>
                  <Button onClick={sendRequest} disabled={!requestBody || loading}>
                    {loading ? 'Sending...' : 'Send Request'}
                  </Button>
                </div>
              </div>
            </div>
          </TabsContent>

          <TabsContent value="wsdl" className="space-y-4">
            <div className="border rounded-lg p-4">
              <h3 className="text-lg font-semibold mb-2">WSDL Configuration</h3>
              <p className="text-sm text-muted-foreground mb-4">Load and configure WSDL files</p>
              <div className="space-y-4">
                <div>
                  <Label htmlFor="wsdl-path">WSDL File Path</Label>
                  <Input
                    id="wsdl-path"
                    placeholder="/path/to/service.wsdl"
                    value={wsdlPath}
                    onChange={(e) => setWsdlPath(e.target.value)}
                  />
                </div>
                <Button onClick={loadWSDL}>Load WSDL</Button>
              </div>
            </div>
          </TabsContent>

          <TabsContent value="environments" className="space-y-4">
            <div className="border rounded-lg p-4">
              <h3 className="text-lg font-semibold mb-2">Environments</h3>
              <p className="text-sm text-muted-foreground mb-4">Manage environment variables</p>
              <div className="space-y-2">
                {environments.map(env => (
                  <div key={env.name} className="flex items-center justify-between p-2 border rounded">
                    <span>{env.name}</span>
                    <span className="text-sm text-muted-foreground">{env.variables.length} variables</span>
                  </div>
                ))}
              </div>
            </div>
          </TabsContent>

          <TabsContent value="history" className="space-y-4">
            <div className="border rounded-lg p-4">
              <h3 className="text-lg font-semibold mb-2">Request History</h3>
              <p className="text-sm text-muted-foreground mb-4">View previous SOAP requests</p>
              <p className="text-muted-foreground">History feature coming soon...</p>
            </div>
          </TabsContent>
        </Tabs>
      </div>

      {response && (
        <div className="w-1/2">
          <div className="border rounded-lg h-full">
            <div className="p-4 border-b">
              <h3 className="text-lg font-semibold">Response</h3>
              <p className="text-sm text-muted-foreground">
                Status: <span className={`inline-block px-2 py-1 rounded text-xs ${response.status >= 200 && response.status < 300 ? 'bg-green-100 text-green-800' : 'bg-red-100 text-red-800'}`}>
                  {response.status}
                </span>
                {' • '}
                Time: {response.latency}ms
              </p>
            </div>
            <div className="p-4">
              <textarea
                value={response.body}
                readOnly
                className="w-full min-h-[400px] p-2 border rounded font-mono text-sm"
              />
            </div>
          </div>
        </div>
      )}
    </div>
  )
}