'use client'

import React, { useState, useEffect, useRef } from 'react'
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogFooter,
} from '@/components/ui/dialog'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import Monaco from '@/components/ui/monaco'
import { run } from '@/lib/utils'
import { toast } from 'sonner'
import { Loader2 } from 'lucide-react'
import { handleAuthError } from '@/app/kube/api'

interface YamlEditorDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  resourceType: string
  resourceName: string
  namespace?: string
  context?: string
  readOnly?: boolean
}

export function YamlEditorDialog({
  open,
  onOpenChange,
  resourceType,
  resourceName,
  namespace,
  context,
  readOnly = false,
}: YamlEditorDialogProps) {
  const [yaml, setYaml] = useState('')
  const [loading, setLoading] = useState(false)
  const [applying, setApplying] = useState(false)
  const [showConfirm, setShowConfirm] = useState(false)
  const focusedElementRef = useRef<Element | null>(null)

  useEffect(() => {
    if (open && resourceType && resourceName) {
      fetchYaml()
    }
  }, [open, resourceType, resourceName, namespace, context])

  useEffect(() => {
    if (!showConfirm && focusedElementRef.current) {
      (focusedElementRef.current as HTMLElement).focus()
      focusedElementRef.current = null
    }
  }, [showConfirm])

  const fetchYaml = async () => {
    setLoading(true)
    try {
      let result: string
      if (readOnly) {
        const args = ['get', resourceType, resourceName, '-o', 'yaml']
        if (namespace) {
          args.splice(1, 0, '-n', namespace)
        }
        if (context) {
          args.splice(1, 0, '--context', context)
        }
        result = await run<string>('run_kubectl', { args, timeoutSeconds: 15 })
      } else {
        result = await run<string>('get_clean_yaml', { resourceType: resourceType, name: resourceName, namespace: namespace || '' })
        .catch(handleAuthError)
      }
      setYaml(result)
      toast.success('YAML loaded successfully')
    } catch (error: any) {
      console.error('Failed to fetch YAML:', error)
      toast.error(`Failed to fetch YAML: ${error.message || error}`)
      onOpenChange(false)
    } finally {
      setLoading(false)
    }
  }

  const handleApply = () => {
    if (!yaml.trim()) {
      toast.error('YAML content is empty')
      return
    }

    focusedElementRef.current = document.activeElement
    setShowConfirm(true)
  }

  const applyChanges = async () => {
    setShowConfirm(false)
    setApplying(true)
    try {
      await run('apply_yaml', { yaml })
      toast.success('YAML applied successfully')
      onOpenChange(false)
    } catch (error: any) {
      console.error('Failed to apply YAML:', error)
      toast.error(`Failed to apply YAML: ${error.message || error}`)
    } finally {
      setApplying(false)
    }
  }

  const handleCancel = () => {
    onOpenChange(false)
  }

  return (
    <>
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-4xl h-[80vh] flex flex-col" onEscapeKeyDown={(event) => event.preventDefault()}>
        <DialogHeader>
          <DialogTitle>
            {readOnly ? 'View' : 'Edit'} YAML - {resourceType}/{resourceName}
            {namespace && ` in ${namespace}`}
          </DialogTitle>
        </DialogHeader>

        <div className="flex-1 h-full min-h-0">
          {loading ? (
            <div className="flex items-center justify-center h-64">
              <Loader2 className="h-8 w-8 animate-spin" />
              <span className="ml-2">Loading YAML...</span>
            </div>
          ) : (
            <Monaco
              height="100%"
              defaultLanguage="yaml"
              value={yaml}
              onChange={(value) => setYaml(value || '')}
              onCmdEnter={readOnly ? undefined : handleApply}
              options={{
                readOnly: readOnly,
                minimap: { enabled: false },
                lineNumbers: 'on',
                scrollBeyondLastLine: false,
                // automaticLayout: true,
              }}
            />
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={handleCancel} disabled={applying}>
            {readOnly ? 'Close' : 'Cancel'}
          </Button>
          {!readOnly && (
            <Button onClick={handleApply} disabled={loading || applying}>
              {applying && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
              Apply
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <AlertDialog open={showConfirm} onOpenChange={setShowConfirm}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Confirm Apply</AlertDialogTitle>
          <AlertDialogDescription>
            Are you sure you want to apply these changes to the Kubernetes resource?
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction onClick={applyChanges}>Apply</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
    </>
  )
}