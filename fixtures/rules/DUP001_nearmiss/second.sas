/*----------------------------------------------------------------------------
  Study   : ABC-001
  Purpose : Something else.
  ----------------------------------------------------------------------------*/
data work.second;
   set sdtm.ae;
   usubjid = catx("-", studyid, siteid, subjid);
   aeterm = strip(event_text);
run;
