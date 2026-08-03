/*----------------------------------------------------------------------------
  Program : DOC001_nearmiss.sas
  Purpose : A header, which is all this rule asks for.
  Input   : SDTM.DM
  Output  : WORK.X
  ----------------------------------------------------------------------------*/
data work.x;
   set sdtm.dm;
   age_group = "ADULT";
run;
